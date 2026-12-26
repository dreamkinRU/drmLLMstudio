#!/usr/bin/env python3
import hashlib
import json
import sqlite3
import sys
from pathlib import Path

APPLICATION_ID = 0x44524D53
USER_VERSION = 3
HISTORY_INDEX = "CREATE INDEX generations_by_session ON generations(session_id)"
OWNERSHIP_V3 = "ALTER TABLE sessions ADD COLUMN owner_id TEXT"
SESSION_ID = "update-acceptance-session"
GENERATION_ID = "update-acceptance-generation"
OWNER_ID = "update-acceptance-owner"
PROMPT = "Preserve SQLite history: ' \" ; --\nsecond line"
SNAPSHOT = '{"model":"acceptance","temperature":0}'
CHECKPOINT_TEXT = "checkpoint text: ' \" ; --\nsecond line"


def repository_root() -> Path:
    return Path(__file__).resolve().parents[3]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def connect_readonly(path: Path) -> sqlite3.Connection:
    return sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)


def create(path: Path) -> None:
    if path.exists():
        raise RuntimeError(f"refusing to overwrite existing database: {path}")
    schema = (repository_root() / "crates/drm-storage/src/schema.sql").read_bytes().decode("utf-8")
    db = sqlite3.connect(path)
    try:
        db.execute("PRAGMA foreign_keys = ON")
        db.executescript(schema)
        db.execute("INSERT INTO schema_migrations(version, definition) VALUES(1, ?)", (schema,))
        db.execute(HISTORY_INDEX)
        db.execute("INSERT INTO schema_migrations(version, definition) VALUES(2, ?)", (HISTORY_INDEX,))
        db.execute(OWNERSHIP_V3)
        db.execute("INSERT INTO schema_migrations(version, definition) VALUES(3, ?)", (OWNERSHIP_V3,))
        db.execute(f"PRAGMA application_id = {APPLICATION_ID}")
        db.execute(f"PRAGMA user_version = {USER_VERSION}")
        db.execute("INSERT INTO sessions(id, owner_id) VALUES(?, ?)", (SESSION_ID, OWNER_ID))
        db.execute(
            "INSERT INTO generations(id, session_id, prompt, snapshot, state, persisted_seq, bytes_written) VALUES(?, ?, ?, ?, ?, ?, ?)",
            (GENERATION_ID, SESSION_ID, PROMPT, SNAPSHOT, "completed", "7", 42),
        )
        db.execute(
            "INSERT INTO checkpoints(generation_id, seq, text) VALUES(?, ?, ?)",
            (GENERATION_ID, "7", CHECKPOINT_TEXT),
        )
        db.commit()
        if db.execute("PRAGMA quick_check").fetchone()[0] != "ok":
            raise RuntimeError("new database failed quick_check")
    finally:
        db.close()
    print(json.dumps({"sha256": digest(path), "application_id": APPLICATION_ID, "user_version": USER_VERSION}))


def verify(path: Path, expected_hash: str) -> None:
    before_hash = digest(path)
    if before_hash != expected_hash:
        raise RuntimeError(f"database bytes changed: expected {expected_hash}, got {before_hash}")
    db = connect_readonly(path)
    try:
        quick_check = db.execute("PRAGMA quick_check").fetchone()[0]
        application_id = db.execute("PRAGMA application_id").fetchone()[0]
        user_version = db.execute("PRAGMA user_version").fetchone()[0]
        session = db.execute("SELECT id, owner_id FROM sessions").fetchall()
        generation = db.execute(
            "SELECT id, session_id, prompt, snapshot, state, persisted_seq, bytes_written FROM generations"
        ).fetchall()
        checkpoint = db.execute("SELECT generation_id, seq, text FROM checkpoints").fetchall()
        migrations = db.execute("SELECT version, definition FROM schema_migrations ORDER BY version").fetchall()
    finally:
        db.close()
    schema = (repository_root() / "crates/drm-storage/src/schema.sql").read_bytes().decode("utf-8")
    expected = {
        "quick_check": "ok",
        "application_id": APPLICATION_ID,
        "user_version": USER_VERSION,
        "session": [(SESSION_ID, OWNER_ID)],
        "generation": [(GENERATION_ID, SESSION_ID, PROMPT, SNAPSHOT, "completed", "7", 42)],
        "checkpoint": [(GENERATION_ID, "7", CHECKPOINT_TEXT)],
        "migrations": [(1, schema), (2, HISTORY_INDEX), (3, OWNERSHIP_V3)],
    }
    actual = {
        "quick_check": quick_check,
        "application_id": application_id,
        "user_version": user_version,
        "session": session,
        "generation": generation,
        "checkpoint": checkpoint,
        "migrations": migrations,
    }
    if actual != expected:
        raise RuntimeError("database content mismatch: " + json.dumps(actual, ensure_ascii=False))
    after_hash = digest(path)
    if after_hash != expected_hash:
        raise RuntimeError(f"read-only verification changed database: {after_hash}")
    print(json.dumps({"status": "PASS", "sha256": after_hash, "quick_check": quick_check, "user_version": user_version}))


def main() -> None:
    if len(sys.argv) < 3:
        raise SystemExit("usage: update_sqlite_acceptance.py create PATH | verify PATH EXPECTED_SHA256")
    command = sys.argv[1]
    path = Path(sys.argv[2])
    if command == "create" and len(sys.argv) == 3:
        create(path)
    elif command == "verify" and len(sys.argv) == 4:
        verify(path, sys.argv[3])
    else:
        raise SystemExit("usage: update_sqlite_acceptance.py create PATH | verify PATH EXPECTED_SHA256")


if __name__ == "__main__":
    main()
