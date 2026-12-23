from __future__ import annotations

from dataclasses import dataclass, field
from hashlib import sha256


@dataclass(slots=True)
class VocabularyEntry:
    """A single vocabulary entry."""
    
    hanzi: str
    """Hanzi characters for the entry"""
    
    pinyin_lexical: str
    """Literal pinyin representation of the entry"""
    pinyin_tonal: str
    """Tonal pinyin representation of the entry"""
    
    english_simple: str
    """Simple English definition of the entry"""
    english_definitions: list[str] = field(default_factory=list)
    """List of all English definitions for the entry"""
    
    part_of_speech: list[str] = field(default_factory=list)
    """Part of speech for the entry"""
    
    tags: list[str] = field(default_factory=list)
    """List of tags associated with the entry"""
    
    sublist_bonuses: list[float] = field(default_factory=list)
    """List of bonuses for each sublist the entry appears in"""
    
    score_spoken: float | None = None
    """Score for spoken frequency of the entry"""
    score_written: float | None = None
    """Score for written frequency of the entry"""
    
    usage_nuance: str | None = None
    """Nuances in usage for the entry"""
    context_note: str | None = None
    """Contextual note for the entry"""
    
    @property
    def node_id(self) -> str:
        """Unique identifier for the entry"""
        return f"{self.hanzi}-{self.pinyin_lexical}"
        
    @property
    def is_single_char(self) -> bool:
        """Entry consists of a single hanzi character"""
        return len(self.hanzi) == 1
        
    @property
    def has_sandhi(self) -> bool:
        """Entry has a sandhi form"""
        return self.pinyin_lexical != self.pinyin_tonal
        
    def components(self) -> tuple[str, ...]:
        """Return the component characters if the entry is a compound"""
        if self.is_single_char:
            return ()
        return tuple(dict.fromkeys(self.hanzi))
        
    def sublist_bonus(self, decay: float = 0.5) -> float:
        """Calculate the total sublist bonus for the entry using geometric decay"""
        ordered = sorted(self.sublist_bonuses, reverse=True)
        return sum(bonus * (decay ** i) for i, bonus in enumerate(ordered))
        

@dataclass(slots=True)
class WordEntry(VocabularyEntry):
    """A word entry."""
    
    hint: str | None = None
    """Hint to disambiguate the word"""
    
    mnemonic: str | None = None
    """Mnemonic to help remember the word"""
    
    classifiers: list[str] = field(default_factory=list)
    """List of classifiers associated with the word"""
    
@dataclass(slots=True)
class IdiomEntry(VocabularyEntry):
    """An idiom entry."""
    
    direct_translation: str | None = None
    """Direct translation of the idiom"""
    
    origin_story: str | None = None
    """Origin story of the idiom"""
    

@dataclass(slots=True)
class SentenceEntry:
    """A sentence entry."""
    
    hanzi: str
    """Hanzi characters for the sentence"""
    english: str
    """English translation of the sentence"""
    pinyin: str
    """Pinyin representation of the sentence"""
    
    source: str
    """Source of the sentence"""
    source_tier: int
    """Tier of the source for naturalness and reliability"""
    
    component_ids: tuple[str, ...] = ()
    """Ids of the vocabulary entries that make up the sentence"""
    
    nat_score: float | None = None
    """Naturalness score of the sentence"""
    
    grammar_notes: str | None = None
    """Grammar notes for the sentence"""
    
    @property
    def node_id(self) -> str:
        """Unique identifier for the sentence entry"""
        return sha256(self.hanzi.encode("utf-8")).hexdigest()