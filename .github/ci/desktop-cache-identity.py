import hashlib
from pathlib import Path

source = Path(".github/workflows/desktop-candidate.yml").read_text(encoding="utf-8")
lines = source.splitlines()
names = ("Select pinned Node from environment manifest", "Ensure Rust 1.100.1 toolchain",
         "Build frontend", "Stage native worker", "Build executable")
parts = [source.split("jobs:", 1)[1].split("    steps:", 1)[0]]
for name in names:
    start = lines.index("      - name: " + name)
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("      - ")), len(lines))
    parts.append("\n".join(lines[start:end]))
print("desktop=" + hashlib.sha256("\n".join(parts).encode()).hexdigest())
