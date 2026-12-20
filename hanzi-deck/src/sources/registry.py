from __future__ import annotations

from dataclasses import dataclass, field

from sources.base import (
    WordSourceProvider,
    IdiomSourceProvider,
    SentenceSourceProvider,
)


@dataclass(slots=True)
class SourceRegistry:
    """Registry for source providers."""

    word_providers: list[WordSourceProvider] = field(default_factory=list)
    """List of word source providers."""
    
    idiom_providers: list[IdiomSourceProvider] = field(default_factory=list)
    """List of idiom source providers."""
    
    sentence_providers: list[SentenceSourceProvider] = field(default_factory=list)
    """List of sentence source providers."""
    
    
    def register_word_provider(self, provider: WordSourceProvider) -> None:
        """Register a word source provider."""
        self.word_providers.append(provider)
        
    def register_idiom_provider(self, provider: IdiomSourceProvider) -> None:
        """Register an idiom source provider."""
        self.idiom_providers.append(provider)
        
    def register_sentence_provider(self, provider: SentenceSourceProvider) -> None:
        """Register a sentence source provider."""
        self.sentence_providers.append(provider)