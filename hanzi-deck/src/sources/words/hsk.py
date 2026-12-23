from __future__ import annotations

import json
from pathlib import Path

from models import WordEntry
from sources.base import WordSourceProvider
from config import AppConfig
from typing import Self

HSK_URL = (
    "https://raw.githubusercontent.com/drkameleon/complete-hsk-vocabulary/refs/heads/main/complete.json"
)

class HSKProvider(WordSourceProvider):
    name = "HSK"
    
    band_bonuses: dict[str, float]
    """Mapping of HSK bands to bonus scores"""
    
    def __init__(self, raw_dir: Path, band_bonuses: dict[str, float]) -> None:
        super().__init__(raw_dir)
        self.band_bonuses = band_bonuses
        
    @classmethod
    def from_config(cls, cfg: AppConfig) -> Self:
        return cls(
            raw_dir=cfg.resolve_path("raw_dir"),
            band_bonuses=cfg.raw["scoring"]["hsk_bonuses"],
        )
        
    def pull_entries(self, force: bool = False) -> Path:
        """Download the HSK vocabulary JSON file if not already present"""
        dest = self.cache_dir / "complete.json"
        return self.download_if_missing(HSK_URL, dest, force=force)
    
    def _bonus_for_band(self, band: str) -> float:
        if band in ["1", "2", "3", "4", "5", "6"]:
            key = f"band_{band}"
        elif band in ["7", "8", "9"]:
            key = "band_7_9"
        else:
            key = "fallback"
        return self.band_bonuses.get(key, 0.0)
        
    def _resolve_levels(self, levels: list[str]) -> tuple[float, list[str]]:
        """Determine which HSK band this entry belongs to"""
        tags: list[str] = []
        
        current_bonuses = [0.0, 0.0, 0.0]
        
        for lvl in levels:
            if lvl.startswith("newest-"):
                band = lvl.removeprefix("newest-")
                bonus = self._bonus_for_band(band)
                
                tags.append(f"hsk_newest_{band}")
                current_bonuses[0] = max(current_bonuses[0], bonus)
            elif lvl.startswith("new-"):
                band = lvl.removeprefix("new-")
                bonus = self._bonus_for_band(band)
                
                tags.append(f"hsk_new_{band}")
                current_bonuses[1] = max(current_bonuses[1], bonus)
            else:
                band = lvl
                bonus = self._bonus_for_band("old")
                
                tags.append(f"hsk_{band.replace('-', '_')}")
                current_bonuses[2] = max(current_bonuses[2], bonus)
                
        if current_bonuses[0] > 0.0:
            bonus = current_bonuses[0]
        elif current_bonuses[1] > 0.0:
            bonus = current_bonuses[1]
        else:
            bonus = current_bonuses[2]

        return bonus, tags
        
    def parse_entries(self, source_path: Path) -> list[WordEntry]:
        """Parse the HSK vocabulary JSON file into WordEntry objects"""
        records = json.loads(source_path.read_text(encoding="utf-8"))
        merged_entries: dict[tuple[str, str], WordEntry] = {}
        
        for record in records:
            bonus, tags = self._resolve_levels(record.get("level", []))
            if not tags:
                continue
            
            hanzi = self.to_simplified(record["simplified"])
            pos = self.map_pos(record.get("pos"))
            
            for form in record.get("forms", []):
                transcriptions = form.get("transcriptions", {})
                
                raw_pinyin = transcriptions.get("numeric")
                pinyin_lexical = (
                    self.normalize_numbered_pinyin(raw_pinyin)
                    if raw_pinyin
                    else self.numbered_pinyin(hanzi)
                )
                pinyin_tonal = self.apply_sandhi(hanzi, pinyin_lexical)
                
                simple_def, definitions = self.clean_definitions(form.get("meanings", []))
                if not simple_def:
                    continue
                
                classifiers = list(
                    dict.fromkeys(
                        self.to_simplified(cl)
                        for cl in form.get("classifiers", [])
                        if cl and cl.strip()
                    )
                )
                
                entry_key = (hanzi, pinyin_lexical)
                if entry_key in merged_entries:
                    existing = merged_entries[entry_key]
                    
                    for tag in tags:
                        if tag not in existing.tags:
                            existing.tags.append(tag)
                            
                    for pos_tag in pos:
                        if pos_tag not in existing.part_of_speech:
                            existing.part_of_speech.append(pos_tag)
                            
                    for defn in definitions:
                        if defn not in existing.english_definitions:
                            existing.english_definitions.append(defn)
                            
                    for cl in classifiers:
                        if cl not in existing.classifiers:
                            existing.classifiers.append(cl)
                            
                    if bonus > 0.0 and bonus not in existing.sublist_bonuses:
                        existing.sublist_bonuses.append(bonus)
                        
                    continue
                
                merged_entries[entry_key] = WordEntry(
                    hanzi=hanzi,
                    pinyin_lexical=pinyin_lexical,
                    pinyin_tonal=pinyin_tonal,
                    english_simple=simple_def,
                    english_definitions=definitions,
                    part_of_speech=list(pos),
                    tags=list(tags),
                    sublist_bonuses=[bonus] if bonus > 0.0 else [],
                    classifiers=classifiers,
                )
        
        return list(merged_entries.values())