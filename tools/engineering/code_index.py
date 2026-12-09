"""Incremental SQLite text index of committed Git blobs (not working-tree files)."""
import sqlite3
import subprocess

def refresh(db, repo, revision="HEAD"):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(repo), *args])
    commit = git("rev-parse", "--verify", revision + "^{commit}").decode().strip()
    entries = {}
    for entry in git("ls-tree", "-r", "-z", commit).split(b"\0"):
        if not entry:
            continue
        meta, raw_path = entry.split(b"\t", 1)
        mode, kind, oid = meta.decode().split()
        if kind != "blob" or mode not in ("100644", "100755"):
            continue
        path = raw_path.decode("utf-8", errors="replace")
        if path.endswith((".rs", ".py", ".ts", ".tsx", ".js", ".mjs", ".toml", ".md")):
            entries[path] = oid
    with db:
        db.execute("CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, oid TEXT NOT NULL)")
        db.execute("CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(path UNINDEXED, body)")
        db.execute("CREATE TABLE IF NOT EXISTS metadata(commit_id TEXT)")
        old = dict(db.execute("SELECT path, oid FROM files"))
        for path in old.keys() - entries.keys():
            db.execute("DELETE FROM files WHERE path=?", (path,))
            db.execute("DELETE FROM search WHERE path=?", (path,))
        for path, oid in entries.items():
            if old.get(path) == oid:
                continue
            data = git("cat-file", "blob", oid)
            db.execute("DELETE FROM search WHERE path=?", (path,))
            db.execute("INSERT OR REPLACE INTO files VALUES (?,?)", (path, oid))
            if len(data) <= 1024 * 1024 and b"\0" not in data:
                db.execute("INSERT INTO search VALUES (?,?)", (path, data.decode("utf-8", errors="replace")))
        db.execute("DELETE FROM metadata")
        db.execute("INSERT INTO metadata VALUES (?)", (commit,))
    return commit

def search(db, query, limit=20):
    if not 1 <= limit <= 100:
        raise ValueError("invalid limit")
    return db.execute("SELECT path, snippet(search,1,'[',']','...',16) FROM search WHERE search MATCH ? ORDER BY rank LIMIT ?", (query, limit)).fetchall()
