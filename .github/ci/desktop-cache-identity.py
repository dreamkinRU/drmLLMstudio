import hashlib
from pathlib import Path

source = Path(".github/workflows/desktop-candidate.yml").read_text(encoding="utf-8")
lines = source.splitlines()
names = ("Select pinned Node from environment manifest", "Ensure Rust 1.100.1 toolchain",
         "Build frontend", "Stage native worker", "Build executable")
desktop = source.split("\n  desktop:\n", 1)[1].split("    steps:", 1)[0]
parts = [line.strip() for line in desktop.splitlines() if line.strip().startswith("runs-on:")]
assert len(parts) == 1, "Missing desktop runner identity"
for name in names:
    start = lines.index("      - name: " + name)
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("      - ")), len(lines))
    parts.append("\n".join(line for line in lines[start:end] if not line.startswith("        if:")))
print("desktop=" + hashlib.sha256("\n".join(parts).encode()).hexdigest())
