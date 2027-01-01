"""Check the Desktop frontend import boundaries and the skin engine purity contract.

Part 1 freezes the current cross-directory import graph of apps/desktop/src
(domains per apps/desktop/DOMAINS.md) as an exact invariant: any edge added or
removed must be a deliberate update of EXPECTED below. Nodes are the domain
directories plus "." for top-level src files (the composition root). Edges
within one directory and imports resolving outside src (packages/, npm
packages) are not tracked. Unlike the Core crate graph, file-level cycles
through the composition root pre-exist, so no acyclicity is asserted.

Part 2 enforces the header contract of packages/visual/skin/engine.mjs
("No DOM, React, IPC or storage"): every import must be relative and stay
inside packages/visual, and DOM/storage/network/Tauri globals are forbidden.
"""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "apps" / "desktop" / "src"
VISUAL = ROOT / "packages" / "visual"
ENGINE = VISUAL / "skin" / "engine.mjs"

EXPECTED = {
    (".", "adapters"), (".", "chat"), (".", "components"), (".", "hooks"),
    (".", "models"), (".", "platform"), (".", "visual"),
    ("adapters", "."), ("adapters", "models"), ("adapters", "platform"),
    ("chat", "."), ("chat", "models"),
    ("components", "."), ("components", "chat"), ("components", "hooks"),
    ("components", "models"), ("components", "adapters"),
    ("components", "visual"),  # #573: VoicePanel reuses visual blocks
    ("hooks", "."), ("hooks", "chat"), ("hooks", "models"),
    ("hooks", "platform"), ("hooks", "visual"),
    ("models", "platform"),  # #573: voiceSettings persists via platform/preferences
}

IMPORT_RE = re.compile(r"""(?:from\s*|import\s*\(\s*|import\s+)["']([^"']+)["']""")
SOURCE_SUFFIXES = {".ts", ".tsx"}

FORBIDDEN_ENGINE_PATTERNS = {
    "DOM document global": r"\bdocument\s*\.",
    "DOM window global": r"\bwindow\s*\.",
    "DOM navigator global": r"\bnavigator\s*\.",
    "localStorage": r"\blocalStorage\b",
    "sessionStorage": r"\bsessionStorage\b",
    "indexedDB": r"\bindexedDB\b",
    "network fetch": r"\bfetch\s*\(",
    "CommonJS require": r"\brequire\s*\(",
    "Tauri globals": r"__TAURI",
}


def node_of(relative):
    parts = relative.parts
    return parts[0] if len(parts) > 1 else "."


def specifiers(text):
    for match in IMPORT_RE.finditer(text):
        yield match.group(1).split("?")[0].split("#")[0]


def frontend_graph():
    edges = set()
    for source in sorted(SRC.rglob("*")):
        if source.suffix not in SOURCE_SUFFIXES:
            continue
        src_node = node_of(source.relative_to(SRC))
        for specifier in specifiers(source.read_text(encoding="utf-8")):
            if not specifier.startswith("."):
                continue
            try:
                target = (source.parent / specifier).resolve().relative_to(SRC.resolve())
            except ValueError:
                continue
            target_node = node_of(target)
            if target_node != src_node:
                edges.add((src_node, target_node))
    return edges


graph = frontend_graph()
unexpected = sorted(graph - EXPECTED)
missing = sorted(EXPECTED - graph)
assert not unexpected and not missing, (
    f"frontend import graph changed; update EXPECTED deliberately: "
    f"unexpected edges: {unexpected}, missing edges: {missing}"
)

engine_text = ENGINE.read_text(encoding="utf-8")
for specifier in specifiers(engine_text):
    assert specifier.startswith("."), (
        f"engine.mjs: bare import {specifier!r} violates the no DOM/React/IPC/storage contract"
    )
    try:
        (ENGINE.parent / specifier).resolve().relative_to(VISUAL.resolve())
    except ValueError:
        raise AssertionError(
            f"engine.mjs: import {specifier!r} leaves packages/visual, violating its standalone contract"
        )
for name, pattern in FORBIDDEN_ENGINE_PATTERNS.items():
    assert not re.search(pattern, engine_text), (
        f"engine.mjs: forbidden {name} violates the no DOM/React/IPC/storage header contract"
    )

print(f"Frontend architecture: {len(graph)} allowed cross-directory edges exact, "
      f"engine.mjs free of DOM/React/IPC/storage imports")

# Part 3: the roadmap ships as two copies; they must stay byte-identical.
import json
ROADMAP_COPIES = (
    ROOT / "apps" / "desktop" / "src" / "visual" / "roadmap.json",
    ROOT / "packages" / "visual" / "components" / "roadmap.json",
)
roadmap_texts = [p.read_text(encoding="utf-8") for p in ROADMAP_COPIES]
assert roadmap_texts[0] == roadmap_texts[1], (
    "roadmap.json copies drifted: "
    + " vs ".join(str(p.relative_to(ROOT)) for p in ROADMAP_COPIES)
    + " — edit both files identically"
)
roadmap = json.loads(roadmap_texts[0])
ids = [item["id"] for item in roadmap]
assert len(ids) == len(set(ids)), f"duplicate roadmap ids: {sorted(i for i in ids if ids.count(i) > 1)}"
print(f"Roadmap: {len(roadmap)} items, both copies identical, ids unique")
