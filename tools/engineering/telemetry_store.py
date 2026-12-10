"""Durable deduplicated span storage."""
import json
import sqlite3
from telemetry_contract import validate

class Store:
    def __init__(self,path):
        self.db=sqlite3.connect(path)
        self.db.execute("CREATE TABLE IF NOT EXISTS spans(trace TEXT, span TEXT, payload TEXT NOT NULL, PRIMARY KEY(trace,span))")
    def put(self,record):
        validate(record)
        payload=json.dumps(record,sort_keys=True,separators=(",",":"))
        key=(record["trace_id"],record["span_id"])
        with self.db:
            self.db.execute("INSERT OR IGNORE INTO spans VALUES(?,?,?)",(*key,payload))
            old=self.db.execute("SELECT payload FROM spans WHERE trace=? AND span=?",key).fetchone()[0]
            if old != payload:
                raise ValueError("conflicting span")
    def records(self):
        return [json.loads(row[0]) for row in self.db.execute("SELECT payload FROM spans ORDER BY trace,span")]
    def close(self):
        self.db.close()
