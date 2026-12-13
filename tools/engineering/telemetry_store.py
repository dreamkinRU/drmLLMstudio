"""Durable deduplicated span storage, serialized across threads."""
import json
import copy
import sqlite3
import threading
from telemetry_contract import validate

class Store:
    def __init__(self,path):
        self._lock=threading.RLock()
        self.db=sqlite3.connect(path, check_same_thread=False)
        try:
            self.db.execute("CREATE TABLE IF NOT EXISTS spans(trace TEXT, span TEXT, payload TEXT NOT NULL, PRIMARY KEY(trace,span))")
        except BaseException:
            try:
                self.db.close()
            except Exception:
                pass  # Preserve the initialization failure.
            raise
    @staticmethod
    def _prepare(record):
        record=copy.deepcopy(record)
        validate(record)
        payload=json.dumps(record,sort_keys=True,separators=(",",":"))
        key=(record["trace_id"],record["span_id"])
        return key, payload

    def _insert(self, key, payload):
        self.db.execute("INSERT OR IGNORE INTO spans VALUES(?,?,?)",(*key,payload))
        old=self.db.execute("SELECT payload FROM spans WHERE trace=? AND span=?",key).fetchone()[0]
        if old != payload:
            raise ValueError("conflicting span")
    def put(self, record):
        key, payload = self._prepare(record)
        with self._lock, self.db:
            self._insert(key, payload)

    def put_many(self, records):
        """Atomically persist up to 1000 spans; conflicts roll back the batch."""
        prepared = []
        for record in records:
            if len(prepared) >= 1000:
                raise ValueError("batch limit exceeded")
            prepared.append(self._prepare(record))
        with self._lock, self.db:
            for key, payload in prepared:
                self._insert(key, payload)

    def records(self):
        with self._lock:
            return [json.loads(row[0]) for row in self.db.execute("SELECT payload FROM spans ORDER BY trace,span")]
    def page(self, limit=1000, after=None):
        """Read a bounded keyset page; not a snapshot across calls."""
        if type(limit) is not int or not 1 <= limit <= 10000:
            raise ValueError("invalid page limit")
        if after is not None and (not isinstance(after, tuple) or len(after) != 2
                                  or any(not isinstance(v, str) for v in after)):
            raise ValueError("invalid page cursor")
        with self._lock:
            if after is None:
                rows = self.db.execute(
                    "SELECT payload FROM spans ORDER BY trace,span LIMIT ?", (limit,))
            else:
                rows = self.db.execute(
                    "SELECT payload FROM spans WHERE (trace,span) > (?,?) ORDER BY trace,span LIMIT ?",
                    (*after, limit))
            return [json.loads(row[0]) for row in rows]

    def close(self):
        with self._lock:
            self.db.close()
