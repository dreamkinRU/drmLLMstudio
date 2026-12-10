import json
import os
from pathlib import Path

def load(path):
    p = Path(path)
    return set(json.loads(p.read_text(encoding='utf-8'))) if p.exists() else set()

def save(path, completed):
    p = Path(path)
    tmp = p.with_suffix(p.suffix + '.tmp')
    with tmp.open('w', encoding='utf-8') as f:
        json.dump(sorted(set(completed)), f)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, p)
