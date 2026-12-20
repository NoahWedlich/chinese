from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Any

import yaml


@dataclass(slots=True)
class AppConfig:
    """Application configuration."""

    raw: dict[str, Any]
    """Raw configuration data."""
    
    root_dir: Path
    """Root directory of the application."""
    
    def resolve_path(self, key: str) -> Path:
        """Resolve a path from the configuration."""
        path = Path(self.raw["paths"][key])
        
        if not path.is_absolute():
            path = self.root_dir / path
            
        return path.resolve()
        
    @classmethod
    def load(cls, config_path: Path) -> AppConfig:
        """Load configuration from a YAML file."""
        
        resolved = config_path.resolve()
        
        with resolved.open("r", encoding="utf-8") as f:
            data = yaml.safe_load(f)
            
        return cls(raw=data, root_dir=resolved.parent.parent)