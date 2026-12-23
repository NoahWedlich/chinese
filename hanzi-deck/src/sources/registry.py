from __future__ import annotations

import importlib
import pkgutil
from dataclasses import dataclass, field

import sources as sources_pkg
from config import AppConfig
from sources.base import (
    SourceProvider,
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
    
    @classmethod
    def discover(cls, cfg: AppConfig, enabled: set[str] | None = None) -> SourceRegistry:
        """Discover and instantiate source providers from the sources package."""
        for module_info in pkgutil.walk_packages(
            sources_pkg.__path__,
            prefix=sources_pkg.__name__ + ".",
        ):
            leaf = module_info.name.rsplit(".", 1)[-1]
            if leaf.startswith("_"):
                continue
            
            importlib.import_module(module_info.name)
            
        for enabled_name in (enabled or set()):
            if enabled_name not in SourceProvider._registered_providers:
                raise ValueError(f"Unknown source provider: {enabled_name}")
            
        registry = cls()
        for provider_cls in SourceProvider._registered_providers.values():
            if enabled is not None and provider_cls.name not in enabled:
                continue
            
            if provider_cls.name == "":
                continue
            
            provider_instance = provider_cls.from_config(cfg)
            
            if isinstance(provider_instance, WordSourceProvider):
                registry.word_providers.append(provider_instance)
            elif isinstance(provider_instance, IdiomSourceProvider):
                registry.idiom_providers.append(provider_instance)
            elif isinstance(provider_instance, SentenceSourceProvider):
                registry.sentence_providers.append(provider_instance)
            
        return registry