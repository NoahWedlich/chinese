from __future__ import annotations

from abc import ABC, abstractmethod
from pathlib import Path
from typing import Generic, TypeVar

from models import WordEntry, IdiomEntry, SentenceEntry

EntryT = TypeVar("EntryT", WordEntry, IdiomEntry, SentenceEntry)


class SourceProvider(ABC, Generic[EntryT]):
    """Abstract base class for a source provider."""
    
    name: str
    """Name of the source provider"""
    bonus: float = 0.0
    """Bonus score for entries from this source provider"""
    
    cache_dir: Path
    """Directory for caching source data"""
    
    def __init__(self, raw_dir: Path) -> None:
        self.cache_dir = raw_dir / "cache" / self.name
        self.cache_dir.mkdir(parents=True, exist_ok=True)
        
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
        

class WordSourceProvider(SourceProvider[WordEntry]):
    """Abstract base class for a word source provider."""
    
class IdiomSourceProvider(SourceProvider[IdiomEntry]):
    """Abstract base class for an idiom source provider."""
    
class SentenceSourceProvider(SourceProvider[SentenceEntry]):
    """Abstract base class for a sentence source provider."""