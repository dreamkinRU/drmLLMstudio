"""SQLite transactional reference store; shared GitHub CAS adapter is separate."""
import sqlite3
from contextlib import closing
from agent_lease import Lease, acquire, renew, release

class Ledger:
    def __init__(self, path):
        self.path = path
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("CREATE TABLE IF NOT EXISTS leases (key TEXT PRIMARY KEY, owner TEXT NOT NULL, fence INTEGER NOT NULL, expires INTEGER NOT NULL)")

    def change(self, key, operation, *args):
        if not key:
            raise ValueError("empty key")
        db = sqlite3.connect(self.path, timeout=10)
        try:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT owner,fence,expires FROM leases WHERE key=?", (key,)).fetchone()
            result = operation(Lease(*row) if row else None, *args)
            db.execute("INSERT INTO leases VALUES (?,?,?,?) ON CONFLICT(key) DO UPDATE SET owner=excluded.owner,fence=excluded.fence,expires=excluded.expires", (key,result.owner,result.fence,result.expires))
            db.commit()
            return result
        finally:
            db.close()

    def acquire(self, key, owner, now, ttl):
        return self.change(key, acquire, owner, now, ttl)

    def renew(self, key, owner, fence, now, ttl):
        return self.change(key, renew, owner, fence, now, ttl)

    def release(self, key, owner, fence, now):
        return self.change(key, release, owner, fence, now)
