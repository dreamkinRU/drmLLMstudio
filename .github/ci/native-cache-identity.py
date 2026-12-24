import hashlib
from pathlib import Path

# Hash effective native build and focused test steps, including environment and flags.
source = Path(".github/workflows/desktop-candidate.yml").read_text(encoding="utf-8")
lines = source.splitlines()
def step(name):
    start = lines.index("      - name: " + name)
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("      - ")), len(lines))
    return "\n".join(lines[start:end])
def digest(names):
    return hashlib.sha256("\n".join(step(name) for name in names).encode()).hexdigest()
compact = ["Install pinned Vulkan SDK for Windows native worker", "Prepare compact compiler tools"]
print("compact=" + digest(compact))
print("worker=" + digest(compact + [
    "Build native CPU/Vulkan GGUF worker for Portable",
]))

print("worker_tests=" + digest(compact + ["Build native CPU/Vulkan GGUF worker for Portable", "Test local resident terminal telemetry"]))
