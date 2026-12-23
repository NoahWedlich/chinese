from __future__ import annotations

import json
import sqlite3
from collections.abc import Iterable
from itertools import islice
from pathlib import Path
from typing import Any

import genanki

from models import (
    VocabularyEntry,
    WordEntry,
    IdiomEntry,
    SentenceEntry,
)

def _batched(items: Iterable[Any], batch_size: int = 450) -> Iterable[list[Any]]:
    """Yield successive batches of items."""
    it = iter(items)
    while batch := list(islice(it, batch_size)):
        yield batch

class AppDatabase:
    """Application database interface."""
    
    conn: sqlite3.Connection
    """SQLite connection."""

    SCHEMA_SQL: str = """
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS vocab_nodes (
            node_id             TEXT PRIMARY KEY,
            guid                TEXT NOT NULL UNIQUE,
            node_type           TEXT NOT NULL CHECK (node_type IN ('word', 'idiom')),
            hanzi               TEXT NOT NULL,
            pinyin_lexical      TEXT NOT NULL,
            pinyin_tonal        TEXT NOT NULL,
            english_simple      TEXT NOT NULL,
            english_definitions TEXT NOT NULL DEFAULT '[]',
            part_of_speech      TEXT NOT NULL DEFAULT '[]',
            tags                TEXT NOT NULL DEFAULT '[]',
            sublist_bonuses     TEXT NOT NULL DEFAULT '[]',
            score_spoken        REAL,
            score_written       REAL,
            base_priority       REAL NOT NULL DEFAULT 0.0,
            classifiers         TEXT NOT NULL DEFAULT '[]'
        );

        CREATE TABLE IF NOT EXISTS dependencies (
            parent_word_id  TEXT NOT NULL,
            req_char_id     TEXT NOT NULL,
            PRIMARY KEY (parent_word_id, req_char_id),
            FOREIGN KEY (parent_word_id) REFERENCES vocab_nodes(node_id) ON DELETE CASCADE,
            FOREIGN KEY (req_char_id)    REFERENCES vocab_nodes(node_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS sentences (
            node_id         TEXT PRIMARY KEY,
            guid            TEXT NOT NULL UNIQUE,
            hanzi           TEXT NOT NULL,
            pinyin          TEXT NOT NULL DEFAULT '',
            english         TEXT NOT NULL,
            source          TEXT NOT NULL,
            source_tier     INTEGER NOT NULL,
            nat_score       REAL
        );

        CREATE TABLE IF NOT EXISTS sentence_tokens (
            sent_node_id    TEXT NOT NULL,
            vocab_node_id   TEXT NOT NULL,
            PRIMARY KEY (sent_node_id, vocab_node_id),
            FOREIGN KEY (sent_node_id) REFERENCES sentences(node_id) ON DELETE CASCADE,
            FOREIGN KEY (vocab_node_id) REFERENCES vocab_nodes(node_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS llm_cache (
            target_id       TEXT PRIMARY KEY,
            prompt_version  TEXT NOT NULL,
            payload         TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tts_cache (
            text_hash       TEXT NOT NULL,
            file_path       TEXT NOT NULL,
            voice           TEXT NOT NULL,
            PRIMARY KEY (text_hash, voice)
        );

        CREATE TABLE IF NOT EXISTS pitch_svg_cache (
            target_id       TEXT PRIMARY KEY,
            svg_markup      TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS schedule_cards (
            card_due        INTEGER PRIMARY KEY,
            session_idx     INTEGER NOT NULL,
            item_type       TEXT NOT NULL CHECK (item_type IN ('word', 'idiom', 'sentence')),
            target_id       TEXT NOT NULL,
            card_ord        INTEGER NOT NULL,
            is_frozen       INTEGER NOT NULL DEFAULT 0
        );
    """
    
    def __init__(self, db_path: Path) -> None:
        """Initialize the database connection."""
        
        db_path.parent.mkdir(parents=True, exist_ok=True)
                
        self.conn = sqlite3.connect(db_path)
        self.conn.row_factory = sqlite3.Row
        
        self.conn.executescript(self.SCHEMA_SQL)
    
    def close(self) -> None:
        """Close the database connection."""
        self.conn.close()
        
    def _node_guid(self, node_type: str, node_id: str) -> str:
        """Generate a GUID for a node based on its type and ID."""
        return genanki.guid_for("hanzi-deck", node_type, node_id)
        
    def _extract_llm_payload(self, entry: VocabularyEntry | SentenceEntry) -> dict[str, Any]:
        """Extract the relevant fields from an entry for LLM caching."""
        
        if isinstance(entry, WordEntry):
            raw = {
                "usage_nuance": entry.usage_nuance,
                "context_note": entry.context_note,
                "hint": entry.hint,
                "mnemonic": entry.mnemonic,
            }
        elif isinstance(entry, IdiomEntry):
            raw = {
                "usage_nuance": entry.usage_nuance,
                "context_note": entry.context_note,
                "direct_translation": entry.direct_translation,
                "origin_story": entry.origin_story,
            }
        elif isinstance(entry, SentenceEntry):
            raw = {
                "grammar_notes": entry.grammar_notes,
            }
        else:
            raise ValueError(f"Unsupported entry type: {type(entry)}")
            
        return {k: v for k, v in raw.items() if v is not None}
        
    def _upsert_llm_cache(
        self,
        target_id: str,
        prompt_version: str,
        payload: dict[str, Any]
    ) -> None:
        """Insert or update an LLM cache entry."""
        if not payload:
            return
        
        existing = self.conn.execute(
            "SELECT payload FROM llm_cache WHERE target_id = ?",
            (target_id,)
        ).fetchone()
        
        merged = json.loads(existing["payload"]) if existing else {}
        merged.update(payload)
        
        self.conn.execute(
            """
            INSERT INTO llm_cache (target_id, prompt_version, payload)
            VALUES (?, ?, ?)
            ON CONFLICT(target_id) DO UPDATE SET
                prompt_version = excluded.prompt_version,
                payload        = excluded.payload
            """,
            (target_id, prompt_version, json.dumps(merged, ensure_ascii=False))
        )
        
    def upsert_llm_cache(self, target_id: str, prompt_version: str, payload: dict[str, Any]) -> None:
        """Insert or update an LLM cache entry."""
        with self.conn:
            self._upsert_llm_cache(target_id, prompt_version, payload)
        
    def get_llm_cache(
        self,
        target_id: str,
        prompt_version: str | None = None
    ) -> dict[str, Any] | None:
        """Retrieve the LLM cache for a given target ID."""
        
        if prompt_version is None:
            row = self.conn.execute(
                "SELECT payload FROM llm_cache WHERE target_id = ?",
                (target_id,)
            ).fetchone()
        else:
            row = self.conn.execute(
                "SELECT payload FROM llm_cache WHERE target_id = ? AND prompt_version = ?",
                (target_id, prompt_version)
            ).fetchone()
            
        return json.loads(row["payload"]) if row else None
            
    def find_missing_llm_entries(
        self,
        target_ids: Iterable[str],
        prompt_version: str | None = None
    ) -> list[str]:
        """Find target IDs that are missing from the LLM cache."""
        
        ids = list(target_ids)
        if not ids:
            return []
            
        result: list[str] = []
        
        for batch in _batched(ids):
            placeholders = ",".join("?" for _ in batch)
            
            if prompt_version is None:
                rows = self.conn.execute(
                    f"""
                    SELECT target_id FROM llm_cache
                    WHERE target_id IN ({placeholders})
                    """,
                    (*batch,)
                ).fetchall()
            else:
                rows = self.conn.execute(
                    f"""
                    SELECT target_id FROM llm_cache
                    WHERE target_id IN ({placeholders}) AND prompt_version = ?
                    """,
                    (*batch, prompt_version)
                ).fetchall()
                
            cached_ids = {row["target_id"] for row in rows}
            result.extend([tid for tid in batch if tid not in cached_ids])
        return result

    def remove_llm_cache(self, target_ids: Iterable[str]) -> None:
        """Invalidate LLM cache entries for the given target IDs."""
        
        ids = list(target_ids)
        if not ids:
            return
            
        with self.conn:
            for batch in _batched(ids):
                placeholders = ",".join("?" for _ in batch)
            
                self.conn.execute(
                    f"DELETE FROM llm_cache WHERE target_id IN ({placeholders})",
                    batch
                )
        
    def save_vocab_entries(
        self,
        entries: Iterable[VocabularyEntry],
        priorities: dict[str, float] | None = None,
        prompt_version: str = "v1"
    ) -> None:
        """Save vocabulary entries to the database."""
        priority_map = priorities or {}
        
        with self.conn:
            for entry in entries:
                if isinstance(entry, WordEntry):
                    node_type = "word"
                    classifiers = json.dumps(entry.classifiers, ensure_ascii=False)
                elif isinstance(entry, IdiomEntry):
                    node_type = "idiom"
                    classifiers = json.dumps([], ensure_ascii=False)
                else:
                    raise ValueError(f"Unsupported entry type: {type(entry)}")
                    
                self.conn.execute(
                    """
                    INSERT INTO vocab_nodes (
                        node_id, guid, node_type, hanzi, pinyin_lexical, pinyin_tonal, english_simple,
                        english_definitions, part_of_speech, tags, sublist_bonuses, score_spoken,
                        score_written, base_priority, classifiers
                    )
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(node_id) DO UPDATE SET
                        node_type           = excluded.node_type,
                        hanzi               = excluded.hanzi,
                        pinyin_lexical      = excluded.pinyin_lexical,
                        pinyin_tonal        = excluded.pinyin_tonal,
                        english_simple      = excluded.english_simple,
                        english_definitions = excluded.english_definitions,
                        part_of_speech      = excluded.part_of_speech,
                        tags                = excluded.tags,
                        sublist_bonuses     = excluded.sublist_bonuses,
                        score_spoken        = excluded.score_spoken,
                        score_written       = excluded.score_written,
                        base_priority       = excluded.base_priority,
                        classifiers         = excluded.classifiers
                    """,
                    (
                        
                        entry.node_id,
                        self._node_guid(node_type, entry.node_id),
                        node_type,
                        entry.hanzi,
                        entry.pinyin_lexical,
                        entry.pinyin_tonal,
                        entry.english_simple,
                        json.dumps(entry.english_definitions, ensure_ascii=False),
                        json.dumps(entry.part_of_speech or [], ensure_ascii=False),
                        json.dumps(entry.tags, ensure_ascii=False),
                        json.dumps(entry.sublist_bonuses, ensure_ascii=False),
                        entry.score_spoken,
                        entry.score_written,
                        priority_map.get(entry.node_id, 0.0),
                        classifiers
                    )
                )
                
                self._upsert_llm_cache(
                    target_id=entry.node_id,
                    prompt_version=prompt_version,
                    payload=self._extract_llm_payload(entry)
                )
                
    def _hydrate_vocab_row(self, row: sqlite3.Row) -> WordEntry | IdiomEntry:
        """Convert a database row into a VocabularyEntry."""
        
        if "payload" in row.keys() and row["payload"] is not None:
            llm_payload = json.loads(row["payload"])
        else:
            llm_payload = {}
        
        common = {
            "hanzi":               row["hanzi"],
            "pinyin_lexical":      row["pinyin_lexical"],
            "pinyin_tonal":        row["pinyin_tonal"],
            "english_simple":      row["english_simple"],
            "english_definitions": json.loads(row["english_definitions"]),
            "part_of_speech":      json.loads(row["part_of_speech"]),
            "tags":                json.loads(row["tags"]),
            "sublist_bonuses":     json.loads(row["sublist_bonuses"]),
            "score_spoken":        row["score_spoken"],
            "score_written":       row["score_written"],
            "usage_nuance":        llm_payload.get("usage_nuance"),
            "context_note":        llm_payload.get("context_note"),
        }
        
        if row["node_type"] == "word":
            return WordEntry(
                **common,
                hint=llm_payload.get("hint"),
                mnemonic=llm_payload.get("mnemonic"),
                classifiers=json.loads(row["classifiers"]),
            )
        elif row["node_type"] == "idiom":
            return IdiomEntry(
                **common,
                direct_translation=llm_payload.get("direct_translation"),
                origin_story=llm_payload.get("origin_story"),
            )
        else:
            raise ValueError(f"Unsupported node type: {row['node_type']}")
            
    def load_vocab_entries(
        self,
        node_ids: Iterable[str] | None = None,
        prompt_version: str | None = None
    ) -> dict[str, WordEntry | IdiomEntry]:
        """Load vocabulary entries from the database."""
        
        filter_clause = f"AND c.prompt_version = ?" if prompt_version else ""
        filter_args = [prompt_version] if prompt_version else []
        
        base_query = f"""
            SELECT v.*, c.payload
            FROM vocab_nodes AS v
            LEFT JOIN llm_cache AS c
                ON v.node_id = c.target_id
                {filter_clause}
        """
        
        if node_ids is None:
            rows = self.conn.execute(base_query, filter_args).fetchall()
        else:
            ids = list(node_ids)
            if not ids:
                return {}
                
            rows: list[sqlite3.Row] = []
            for batch in _batched(ids):
                placeholders = ",".join("?" for _ in batch)
                
                rows.extend(self.conn.execute(
                    f"{base_query} WHERE v.node_id IN ({placeholders})",
                    filter_args + batch
                ).fetchall())
            
        return {row["node_id"]: self._hydrate_vocab_row(row) for row in rows}
        
    def update_vocab_dependencies(self, edges: Iterable[tuple[str, str]]) -> None:
        """Update the dependencies between vocabulary entries."""
        
        with self.conn:
            self.conn.execute("DELETE FROM dependencies")
            self.conn.executemany(
                """
                INSERT OR IGNORE INTO dependencies (parent_word_id, req_char_id)
                VALUES (?, ?)
                """,
                edges
            )
            
    def get_vocab_dependencies(self) -> dict[str, set[str]]:
        """Get the dependencies between vocabulary entries."""
        
        rows = self.conn.execute(
            "SELECT parent_word_id, req_char_id FROM dependencies"
        ).fetchall()
        
        deps: dict[str, set[str]] = {}
        for row in rows:
            parent = row["parent_word_id"]
            req = row["req_char_id"]
            
            deps.setdefault(parent, set()).add(req)
        
        return deps

    def save_sentence_entries(
        self,
        entries: Iterable[SentenceEntry],
        prompt_version: str = "v1"
    ) -> None:
        """Save sentence entries to the database."""
        
        with self.conn:
            for entry in entries:
                self.conn.execute(
                    """
                    INSERT INTO sentences (
                        node_id, guid, hanzi, pinyin, english,
                        source, source_tier, nat_score
                    )
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(node_id) DO UPDATE SET
                        hanzi       = excluded.hanzi,
                        pinyin      = excluded.pinyin,
                        english     = excluded.english,
                        source      = excluded.source,
                        source_tier = excluded.source_tier,
                        nat_score   = excluded.nat_score
                    """,
                    (
                        entry.node_id,
                        self._node_guid("sentence", entry.node_id),
                        entry.hanzi,
                        entry.pinyin,
                        entry.english,
                        entry.source,
                        entry.source_tier,
                        entry.nat_score
                    )
                )
                
                self.conn.execute(
                    """
                    DELETE FROM sentence_tokens WHERE sent_node_id = ?
                    """,
                    (entry.node_id,)
                )
                
                if entry.component_ids:
                    self.conn.executemany(
                        """
                        INSERT OR IGNORE INTO sentence_tokens (sent_node_id, vocab_node_id)
                        VALUES (?, ?)
                        """,
                        ((entry.node_id, comp_id) for comp_id in entry.component_ids)
                    )
                    
                self._upsert_llm_cache(
                    target_id=entry.node_id,
                    prompt_version=prompt_version,
                    payload=self._extract_llm_payload(entry)
                )
        
    def load_sentence_entries(
        self,
        node_ids: Iterable[str] | None = None,
        prompt_version: str | None = None
    ) -> dict[str, SentenceEntry]:
        """Load sentence entries from the database."""
        
        filter_clause = f"AND c.prompt_version = ?" if prompt_version else ""
        filter_args = [prompt_version] if prompt_version else []
        
        base_query = f"""
            SELECT s.*, c.payload
            FROM sentences AS s
            LEFT JOIN llm_cache AS c
                ON s.node_id = c.target_id
                {filter_clause}
        """
        
        if node_ids is None:
            rows = self.conn.execute(base_query, filter_args).fetchall()
            
            token_rows = self.conn.execute(
                "SELECT sent_node_id, vocab_node_id FROM sentence_tokens ORDER BY rowid"
            ).fetchall()
        else:
            ids = list(node_ids)
            if not ids:
                return {}
                
            rows: list[sqlite3.Row] = []
            token_rows: list[sqlite3.Row] = []
            
            for batch in _batched(ids):
                placeholders = ",".join("?" for _ in batch)
                
                rows.extend(self.conn.execute(
                    f"{base_query} WHERE s.node_id IN ({placeholders})",
                    filter_args + batch
                ).fetchall())
                
                token_rows.extend(self.conn.execute(
                    f"""
                    SELECT sent_node_id, vocab_node_id
                    FROM sentence_tokens
                    WHERE sent_node_id IN ({placeholders})
                    ORDER BY rowid
                    """,
                    batch
                ).fetchall())
            
        tokens_map: dict[str, list[str]] = {}
        for row in token_rows:
            tokens_map.setdefault(row["sent_node_id"], []).append(row["vocab_node_id"])
            
        result: dict[str, SentenceEntry] = {}
        for row in rows:
            if "payload" in row.keys() and row["payload"] is not None:
                llm_payload = json.loads(row["payload"])
            else:
                llm_payload = {}
                
            entry = SentenceEntry(
                hanzi         = row["hanzi"],
                pinyin        = row["pinyin"],
                english       = row["english"],
                source        = row["source"],
                source_tier   = row["source_tier"],
                nat_score     = row["nat_score"],
                component_ids = tuple(tokens_map.get(row["node_id"], ())),
                grammar_notes = llm_payload.get("grammar_notes"),
            )
            
            result[row["node_id"]] = entry
        
        return result

    def upsert_tts_cache(
        self,
        text_hash: str,
        file_path: Path | str,
        voice: str
    ) -> None:
        """Insert or update a TTS cache entry."""
        
        with self.conn:
            self.conn.execute(
                """
                INSERT INTO tts_cache (text_hash, file_path, voice)
                VALUES (?, ?, ?)
                ON CONFLICT(text_hash, voice) DO UPDATE SET
                    file_path = excluded.file_path,
                    voice     = excluded.voice
                """,
                (text_hash, str(file_path), voice)
            )
            
    def get_tts_path(self, text_hash: str, voice: str) -> Path | None:
        """Retrieve the file path for a given text hash from the TTS cache."""
        
        row = self.conn.execute(
            "SELECT file_path FROM tts_cache WHERE text_hash = ? AND voice = ?",
            (text_hash, voice)
        ).fetchone()
        
        return Path(row["file_path"]) if row else None
        
    def get_missing_tts_entries(
        self,
        text_hashes: Iterable[str],
        voice: str
    ) -> list[str]:
        """Find text hashes that are missing from the TTS cache for a given voice."""
        
        hashes = list(text_hashes)
        if not hashes:
            return []
            
        rows: list[sqlite3.Row] = []
        
        for batch in _batched(hashes):
            placeholders = ",".join("?" for _ in batch)
            
            rows.extend(self.conn.execute(
                f"""
                SELECT text_hash FROM tts_cache
                WHERE text_hash IN ({placeholders}) AND voice = ?
                """,
                (*batch, voice)
            ).fetchall())
        
        cached_hashes = {row["text_hash"] for row in rows}
        return [th for th in hashes if th not in cached_hashes]
        
    def remove_tts_cache(self, text_hashes: Iterable[str], voice: str) -> None:
        """Remove TTS cache entries for the given text hashes and voice."""
        
        hashes = list(text_hashes)
        if not hashes:
            return
        
        with self.conn:
            for batch in _batched(hashes):
                placeholders = ",".join("?" for _ in batch)
            
                self.conn.execute(
                    f"DELETE FROM tts_cache WHERE text_hash IN ({placeholders}) AND voice = ?",
                    (*batch, voice)
                )
        
    def update_pitch_svgs(self, items: Iterable[tuple[str, str]]) -> None:
        """Update the pitch SVG cache with new items."""
        
        with self.conn:
            self.conn.executemany(
                """
                INSERT INTO pitch_svg_cache (target_id, svg_markup)
                VALUES (?, ?)
                ON CONFLICT(target_id) DO UPDATE SET
                    svg_markup = excluded.svg_markup
                """,
                items
            )
            
    def load_pitch_svgs(self, target_ids: Iterable[str] | None = None) -> dict[str, str]:
        """Load pitch SVGs from the cache."""
        
        base_query = "SELECT target_id, svg_markup FROM pitch_svg_cache"
        
        if target_ids is not None:
            ids = list(target_ids)
            if not ids:
                return {}
                
            rows: list[sqlite3.Row] = []
            for batch in _batched(ids):
                placeholders = ",".join("?" for _ in batch)
                
                rows.extend(self.conn.execute(
                    f"{base_query} WHERE target_id IN ({placeholders})",
                    batch
                ).fetchall())
        else:
            rows = self.conn.execute(base_query).fetchall()
            
        return {row["target_id"]: row["svg_markup"] for row in rows}
        
    def get_missing_pitch_svgs(self, target_ids: Iterable[str]) -> list[str]:
        """Find target IDs that are missing from the pitch SVG cache."""
        
        ids = list(target_ids)
        if not ids:
            return []
            
        rows: list[sqlite3.Row] = []
        for batch in _batched(ids):
            placeholders = ",".join("?" for _ in batch)
            
            rows.extend(self.conn.execute(
                f"""
                SELECT target_id FROM pitch_svg_cache
                WHERE target_id IN ({placeholders})
                """,
                batch
            ).fetchall())
        
        cached_ids = {row["target_id"] for row in rows}
        return [tid for tid in ids if tid not in cached_ids]
        
    def save_schedule(
        self,
        rows: Iterable[tuple[int, int, str, str, int, bool]]
    ) -> None:
        """Save a schedule to the database."""
        with self.conn:
            self.conn.execute("DELETE FROM schedule_cards WHERE is_frozen = 0")
            
            self.conn.executemany(
                """
                INSERT INTO schedule_cards (
                    card_due, session_idx, item_type,
                    target_id, card_ord, is_frozen
                )
                VALUES (?, ?, ?, ?, ?, ?)
                ON CONFLICT(card_due) DO UPDATE SET
                    card_due    = excluded.card_due,
                    session_idx = excluded.session_idx,
                    item_type   = excluded.item_type,
                    target_id   = excluded.target_id,
                    card_ord    = excluded.card_ord,
                    is_frozen   = excluded.is_frozen
                WHERE schedule_cards.is_frozen = 0
                """,
                (
                    (due, sess_idx, item_type, target_id, card_ord, int(is_frozen))
                    for due, sess_idx, item_type, target_id, card_ord, is_frozen in rows
                )
            )
            
    def load_schedule(self, frozen_only: bool = False) -> list[tuple[int, int, str, str, int, bool]]:
        """Load the schedule from the database."""
        
        where_clause = "WHERE is_frozen = 1" if frozen_only else ""
        
        rows = self.conn.execute(
            f"""
            SELECT card_due, session_idx, item_type, target_id, card_ord, is_frozen
            FROM schedule_cards
            {where_clause}
            ORDER BY card_due ASC, session_idx ASC, card_ord ASC
            """
        ).fetchall()
        
        return [
            (
                row["card_due"],
                row["session_idx"],
                row["item_type"],
                row["target_id"],
                row["card_ord"],
                bool(row["is_frozen"])
            )
            for row in rows
        ]
        
    def freeze_by_guids(self, guids: Iterable[str]) -> int:
        """Freeze schedule entries by their GUIDs."""
        
        rows = [(g,) for g in dict.fromkeys(guids)]
        if not rows:
            return 0
        
        with self.conn:
            self.conn.execute("CREATE TEMP TABLE IF NOT EXISTS _tmp_guids (guid TEXT PRIMARY KEY)")
            self.conn.execute("DELETE FROM _tmp_guids")
            self.conn.executemany("INSERT INTO _tmp_guids (guid) VALUES (?)", rows)
            cur = self.conn.execute(
                """
                UPDATE schedule_cards
                SET is_frozen = 1
                WHERE target_id IN (
                    SELECT v.node_id FROM vocab_nodes AS v
                    JOIN _tmp_guids AS t ON v.guid = t.guid
                    UNION
                    SELECT s.node_id FROM sentences AS s
                    JOIN _tmp_guids AS t ON s.guid = t.guid
                )
                """
            )
            self.conn.execute("DELETE FROM _tmp_guids")
        return cur.rowcount