from __future__ import annotations

import argparse
from pathlib import Path

from config import AppConfig
from db import connect_db


def parse_args() -> argparse.Namespace:
    """Parse command-line arguments."""
    
    parser = argparse.ArgumentParser(
        prog = "hanzi-deck",
        description = "A tool for creating and managing Chinese vocabulary decks.",
    )
    
    parser.add_argument(
        "--config",
        type=Path,
        default=Path("config/weights.yaml"),
        help="Path to the configuration file.",
    )
    
    parser.add_argument(
        "--force-pull",
        action="store_true",
        help="Re-download all source data, ignoring any cached data.",
    )
    
    parser.add_argument(
        "--update-from-anki",
        "type=Path",
        default=None,
        help="Path to an Anki deck file to update the database from.",
    )
    
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Run the pipeline without exporting an Anki deck.",
    )
    
    return parser.parse_args()
    
def main() -> None:
    args = parse_args()
    
    cfg = AppConfig.load(args.config)
    conn = connect_db(cfg.resolve_path("db_path"))
    
    conn.close()
    
    print(f"Initialized database at {cfg.resolve_path('db_path')}")
    
if __name__ == "__main__":
    main()