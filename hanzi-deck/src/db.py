from __future__ import annotations

import sqlite3
from pathlib import Path

SCHEMA_SQL = """
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS vocab_nodes (
    node_id             TEXT PRIMARY KEY,
    guid                TEXT NOT NULL UNIQUE,
    node_type           TEXT NOT NULL CHECK (node_type IN ('word', 'idiom'),
    hanzi               TEXT NOT NULL,
    pinyin_lexical      TEXT NOT NULL,
    pinyin_tonal        TEXT NOT NULL,
    english_simple      TEXT NOT NULL,
    english_definitions TEXT NOT NULL DEFAULT '[]',
    meaning_id          INTEGER NOT NULL,
    part_of_speech      TEXT,
    tags                TEXT NOT NULL DEFAULT '[]',
    sublist_bonuses     TEXT NOT NULL DEFAULT '[]',
    score_spoken        REAL,
    score_written       REAL,
    base_priority       REAL NOT NULL DEFAULT 0.0,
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

CREATE TABLE IF NOT EXISTS llm_cache (
    target_id       TEXT PRIMARY KEY,
    prompt          TEXT NOT NULL,
    payload         TEXT NOT NULL,
);

CREATE TABLE IF NOT EXISTS tts_cache (
    text_hash       TEXT PRIMARY KEY,
    file_path       TEXT NOT NULL,
    voice           TEXT NOT NULL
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


def connect_db(db_path: Path) -> sqlite3.Connection:
    """Connect to the SQLite database and initialize schema if needed."""
    
    db_path.parent.mkdir(parents=True, exist_ok=True)
    
    conn = sqlite3.connect(db_path)
    conn.row_factory = sqlite3.Row
    
    conn.executescript(SCHEMA_SQL)
    
    return conn