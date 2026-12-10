"""Offline inspection; never releases quarantine or resumes work."""
import json
from pathlib import Path
import sqlite3


def inspect_pending(output):
    root = Path(output).resolve(strict=True)
    if (root / ".supervisor-pending").exists():
        return {"status": "legacy_quarantine"}
    path = root / ".supervisor-state.sqlite3"
    if not path.is_file():
        return {"status": "no_ledger"}
    db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, timeout=5)
    try:
        row = db.execute("SELECT id FROM execution WHERE state='pending'").fetchone()
        evidence = None
        if row is not None and db.execute("SELECT name FROM sqlite_master WHERE type='table' AND name='admission_evidence'").fetchone():
            stored = db.execute("SELECT payload FROM admission_evidence WHERE id=?", (row[0],)).fetchone()
            if stored is not None:
                evidence = json.loads(stored[0])
    finally:
        db.close()
    if row is None:
        return {"status": "no_pending"}
    identity = row[0]
    if len(identity) != 32 or any(ch not in "0123456789abcdef" for ch in identity):
        raise ValueError("invalid execution identity")
    directory = root / ("execution-" + identity)
    if directory.is_symlink():
        raise ValueError("execution directory is a link")
    plans = []
    if directory.is_dir():
        for candidate in sorted(directory.glob("plan-*")):
            if candidate.is_symlink() or not candidate.is_dir():
                raise ValueError("invalid plan directory")
            plans.append({"directory": candidate.name,
                          "journal_present": (candidate / "execution-transactions.jsonl").is_file(),
                          "report_present": (candidate / "summary.json").is_file(),
                          "index_present": (candidate / "artifact-index.json").is_file()})
    return {"status": "recovery_required", "execution_id": identity, "admission_evidence": evidence, "plans": plans}


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output")
    args = parser.parse_args()
    print(json.dumps(inspect_pending(args.output), indent=2))
