from __future__ import annotations

import re
import inspect
from abc import ABC, abstractmethod
from pathlib import Path
from typing import Generic, TypeVar, ClassVar, Self, Any
from urllib.request import urlopen

from opencc import OpenCC
from pypinyin import Style, pinyin

from models import WordEntry, IdiomEntry, SentenceEntry
from config import AppConfig

EntryT = TypeVar("EntryT", WordEntry, IdiomEntry, SentenceEntry)

_T2S = OpenCC("t2s")

_SYLLABLE_RE = re.compile(r"^([a-züv:]+)([1-5])?$")
_CL_PREFIX_RE = re.compile(r"^CL\s*", re.IGNORECASE)
_META_PREFIX_RE = re.compile(
    r"^(?:variant of|old variant of|also written|see also|abbr\. for|also pr\.)\b",
    re.IGNORECASE,
)

ICTCLAS_POS_MAP: dict[str, str] = {
    "n": "noun",
    "ng": "noun",
    "nr": "name",
    "ns": "place",
    "nt": "organization",
    "nz": "proper_noun",
    "v": "verb",
    "vd": "verb",
    "vg": "verb",
    "vn": "verb",
    "a": "adjective",
    "ad": "adjective",
    "ag": "adjective",
    "an": "adjective",
    "d": "adverb",
    "dg": "adverb",
    "m": "numeral",
    "mg": "numeral",
    "q": "classifier",
    "r": "pronoun",
    "p": "preposition",
    "c": "conjunction",
    "u": "particle",
    "y": "particle",
    "e": "interjection",
    "o": "onomatopoeia",
    "l": "fixed_expr",
    "i": "idiom",
    "t": "time",
    "f": "direction",
    "s": "location",
    "b": "modifier",
    "z": "descriptive",
}

class SourceProvider(ABC, Generic[EntryT]):
    """Abstract base class for a source provider."""
    
    name: ClassVar[str]
    """Name of the source provider"""
    bonus: ClassVar[float] = 0.0
    """Bonus score for entries from this source provider"""
    
    cache_dir: Path
    """Directory for caching source data"""
    
    auto_register: ClassVar[bool] = True
    """Whether to automatically register this provider in the registry"""
    
    _registered_providers: ClassVar[dict[str, type[SourceProvider[Any]]]] = {}
    
    def __init__(self, raw_dir: Path) -> None:
        self.cache_dir = raw_dir / "cache" / self.name
        self.cache_dir.mkdir(parents=True, exist_ok=True)
        
    def __init_subclass__(cls, **kwargs: Any) -> None:
        super().__init_subclass__(**kwargs)
        if (
            cls.auto_register
            and not inspect.isabstract(cls)
            and hasattr(cls, "name")
        ):
            if cls not in SourceProvider._registered_providers:
                SourceProvider._registered_providers[cls.name] = cls
                
    @classmethod
    def from_config(cls, cfg: AppConfig) -> Self:
        raw_dir = cfg.resolve_path("raw_dir")
        return cls(raw_dir=raw_dir)
        
    @abstractmethod
    def pull_entries(self, force: bool = False) -> Path:
        """Ensure the source data is available locally and return the path to it."""
        
    @abstractmethod
    def parse_entries(self, source_path: Path) -> list[EntryT]:
        """Convert the source data into a list of entries."""
        
    def fetch(self, force: bool = False) -> list[EntryT]:
        """Fetch and parse the entries from the source."""
        source_path = self.pull_entries(force=force)
        return self.parse_entries(source_path)
        
    @staticmethod
    def download_if_missing(url: str, dest: Path, force: bool = False) -> Path:
        """Download a file from a URL if it doesn't exist locally"""
        dest.parent.mkdir(parents=True, exist_ok=True)
        
        temp_dest = dest.with_suffix(dest.suffix + ".tmp")
        
        if force or not dest.exists():
            try:
                with urlopen(url, timeout=30) as response, open(temp_dest, "wb") as out_file:
                    out_file.write(response.read())
                temp_dest.replace(dest)
            except Exception as e:
                temp_dest.unlink(missing_ok=True)
                raise RuntimeError(f"Failed to download {url}: {e}") from e
        
        return dest
        
    @staticmethod
    def to_simplified(text: str) -> str:
        """Convert traditional Chinese text to simplified Chinese"""
        return _T2S.convert(text.strip())
        
    @staticmethod
    def normalize_numbered_pinyin(pinyin_str: str) -> str:
        """Normalize a pinyin string to a standard format"""
        tokens: list[str] = []
        
        normalized = pinyin_str.strip().lower().replace("v", "ü").replace("u:", "ü")
        for syllable in normalized.split():
            match = _SYLLABLE_RE.match(syllable)
            if match:
                base, tone = match.group(1), match.group(2) or "5"
                tokens.append(f"{base}{tone}")
            else:
                raise ValueError(f"Invalid pinyin syllable: {syllable}")
        
        return " ".join(tokens)
        
    @staticmethod
    def numbered_pinyin(text: str) -> str:
        """Convert Chinese text to numbered pinyin"""
        pinyin_list = pinyin(text, style=Style.TONE3, neutral_tone_with_five=True, errors="ignore")
        raw_pinyin = " ".join(syllable[0] for syllable in pinyin_list)
        return SourceProvider.normalize_numbered_pinyin(raw_pinyin)
        
    @staticmethod
    def apply_sandhi(hanzi: str, pinyin_lexical: str) -> str:
        """Derive spoken pinyin from lexical pinyin using sandhi rules"""
        tokens = SourceProvider.normalize_numbered_pinyin(pinyin_lexical).split()
        if len(tokens) <= 1:
            return " ".join(tokens)
            
        bases: list[str] = []
        tones: list[int] = []
        for token in tokens:
            match = _SYLLABLE_RE.match(token)
            if match and match.group(2):
                bases.append(match.group(1))
                tones.append(int(match.group(2)))
        
        chars = list(hanzi)
        spoken_tones = list(tones)
        is_ordinal_yi = len(chars) > 1 and chars[0] == "第"
        
        for i in range(len(tokens) - 1):
            next_tone = spoken_tones[i + 1]
            ch = chars[i] if i < len(chars) else ""
            
            if ch == "不" and bases[i] == "bu" and tones[i] == 4 and next_tone == 4:
                spoken_tones[i] = 2
            elif ch == "一" and bases[i] == "yi" and tones[i] == 1 and not is_ordinal_yi:
                if next_tone == 4:
                    spoken_tones[i] = 2
                elif next_tone in [1, 2, 3]:
                    spoken_tones[i] = 4
                    
        for i in range(len(tokens) - 1):
            if tones[i] == 3 and tones[i + 1] == 3 and spoken_tones[i] == 3:
                spoken_tones[i] = 2
                
        return " ".join(f"{base}{tone}" for base, tone in zip(bases, spoken_tones, strict=True))
        
    @staticmethod
    def map_pos(raw_pos: list[str] | None) -> list[str]:
        """Map raw part-of-speech codes to standardized POS tags"""
        if raw_pos is None:
            return []
            
        mapped: list[str] = []
        for code in raw_pos:
            if isinstance(code, str) and code.strip():
                key = code.strip().lower()
                mapped.append(ICTCLAS_POS_MAP.get(key, key))
        
        return mapped
        
    @classmethod
    def clean_definitions(cls, meanings: list[str]) -> tuple[str, list[str]]:
        """Return (english_simple, full_cleaned_definitions) keeping grammatical notes."""
        cleaned: list[str] = []
        for raw in meanings:
            item = cls.to_simplified(raw)
            if not item or _CL_PREFIX_RE.match(item):
                continue
            if _META_PREFIX_RE.match(item):
                continue
            cleaned.append(item)

        if not cleaned:
            return "", []

        return cleaned[0], cleaned

class WordSourceProvider(SourceProvider[WordEntry]):
    """Abstract base class for a word source provider."""
    
class IdiomSourceProvider(SourceProvider[IdiomEntry]):
    """Abstract base class for an idiom source provider."""
    
class SentenceSourceProvider(SourceProvider[SentenceEntry]):
    """Abstract base class for a sentence source provider."""
    
    source_tier: int
    """Tier of the source provider for sentence entries"""