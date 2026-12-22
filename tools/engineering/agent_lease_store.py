"""SQLite transactional reference store; shared GitHub CAS adapter is separate."""
import sqlite3
from contextlib import closing
from agent_clock import wall_seconds
from agent_lease import Lease, acquire, renew, release

class Ledger:
    def __init__(self, path, clock=wall_seconds):
        self.path = path
        self._clock = clock
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("CREATE TABLE IF NOT EXISTS leases (key TEXT PRIMARY KEY, owner TEXT NOT NULL, fence INTEGER NOT NULL, expires INTEGER NOT NULL)")

    def _change(self, key, operation, *args):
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

    def acquire(self, key, owner, ttl):
        return self._change(key, lambda current: acquire(current, owner, self._clock(), ttl))

    def renew(self, key, owner, fence, ttl):
        return self._change(key, lambda current: renew(current, owner, fence, self._clock(), ttl))

    def release(self, key, owner, fence):
        return self._change(key, lambda current: release(current, owner, fence, self._clock()))
