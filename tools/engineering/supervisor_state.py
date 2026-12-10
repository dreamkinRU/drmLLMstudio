"""SQLite admission ledger for trusted local output directories."""
import sqlite3
import uuid
from pathlib import Path
from process_supervisor import UncertainExecution


class Ledger:
    def __init__(self, root):
        self.path = Path(root) / ".supervisor-state.sqlite3"

    def _connect(self):
        db = sqlite3.connect(self.path, timeout=5)
        try:
            db.execute("PRAGMA synchronous=FULL")
            db.execute("CREATE TABLE IF NOT EXISTS execution (id TEXT PRIMARY KEY, state TEXT NOT NULL CHECK(state IN ('pending','confirmed')))")
            db.execute("CREATE TABLE IF NOT EXISTS admission_evidence (id TEXT PRIMARY KEY, payload TEXT NOT NULL)")
            db.execute("CREATE UNIQUE INDEX IF NOT EXISTS one_pending ON execution(state) WHERE state='pending'")
            return db
        except BaseException:
            db.close()
            raise

    def begin(self, *, evidence=None):
        execution_id = uuid.uuid4().hex
        db = self._connect()
        try:
            with db:
                db.execute("INSERT INTO execution VALUES (?, 'pending')", (execution_id,))
                if evidence is not None:
                    import json
                    db.execute("INSERT INTO admission_evidence VALUES (?, ?)", (execution_id, json.dumps(evidence, sort_keys=True, allow_nan=False)))
            return execution_id
        except sqlite3.IntegrityError as exc:
            raise UncertainExecution("previous execution requires recovery review") from exc
        finally:
            db.close()

    def pending(self):
        """Read the unresolved execution identifier without releasing admission."""
        db = self._connect()
        try:
            row = db.execute("SELECT id FROM execution WHERE state='pending'").fetchone()
            return None if row is None else row[0]
        finally:
            db.close()

    def confirm(self, execution_id):
        db = self._connect()
        try:
            with db:
                cursor = db.execute("UPDATE execution SET state='confirmed' WHERE id=? AND state='pending'", (execution_id,))
                if cursor.rowcount != 1:
                    raise UncertainExecution("execution admission lost")
        finally:
            db.close()
