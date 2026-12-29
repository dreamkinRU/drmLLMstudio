"""Check the first Core dependency direction and unsafe-code boundary."""
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = {
    "drm-runtime": set(),
    "drm-contracts": set(),
    "drm-storage": {"drm-contracts"},
    "drm-policy": {"drm-contracts"},
    "drm-resources": set(),
    "drm-platform": set(),
    "drm-llm": set(),
    "drm-obs": set(),
    "drm-ecosystem": set(),
    "drm-memory": {"drm-contracts", "drm-storage"},
    "drm-capability": {"drm-contracts"},
    "drm-router": {"drm-contracts"},
    # WP A4: router depends only on shared contracts; no cycles.
    # Composition root wires the LLM domain; Foundation remains independent.
    "drm-composition": {"drm-llm", "drm-contracts", "drm-runtime", "drm-storage", "drm-policy", "drm-resources", "drm-platform"},
}
workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]
graph = {}
for member in workspace["members"]:
    path = ROOT / member
    doc = tomllib.loads((path / "Cargo.toml").read_text(encoding="utf-8"))
    name = doc["package"]["name"]
    assert name not in graph, name
    deps = doc.get("dependencies", {})
    graph[name] = {key for key, value in deps.items() if isinstance(value, dict) and "path" in value}
    assert (path / "src/lib.rs").is_file(), name
    if name != "drm-platform":
        assert "#![forbid(unsafe_code)]" in (path / "src/lib.rs").read_text(encoding="utf-8"), name
    for source in (path / "src").rglob("*.rs"):
        if source.relative_to(ROOT).as_posix() not in {
            "crates/drm-platform/src/dxgi.rs",
            "crates/drm-platform/src/windows_acl.rs",
        }:
            assert "unsafe {" not in source.read_text(encoding="utf-8"), str(source)
assert graph == EXPECTED, graph
remaining = dict(graph)
while remaining:
    ready = {name for name, deps in remaining.items() if not deps.intersection(remaining)}
    assert ready, f"dependency cycle: {remaining}"
    for name in ready:
        del remaining[name]
print(f"Core architecture: {len(graph)} crates, exact allowed path-dependency graph, no cycles")
