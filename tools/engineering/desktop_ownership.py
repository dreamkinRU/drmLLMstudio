"""Read-only lexical Desktop import ownership check.

Checks literal imports/re-exports/require from TypeScript files. Relative
paths are normalized without touching the imported target. Alias resolution,
computed imports and template interpolation require separate source review.
"""
import argparse
import posixpath
import re
from pathlib import Path

_TOKEN = re.compile(
    r"(?P<space>\s+)|(?P<comment>//[^\n]*|/\*[\s\S]*?\*/)"
    r"|(?P<string>'(?:\\[\s\S]|[^'\\])*'|\"(?:\\[\s\S]|[^\"\\])*\")"
    r"|(?P<template>`(?:\\[\s\S]|[^`\\])*`)"
    r"|(?P<word>[A-Za-z_$][\w$]*)|(?P<punct>.)"
)
_ESCAPE = re.compile(r"\\(?:u\{([0-9a-fA-F]+)\}|u([0-9a-fA-F]{4})|x([0-9a-fA-F]{2})|([\s\S]))")


def _unquote(value):
    def replace(match):
        encoded = next((x for x in match.groups()[:3] if x is not None), None)
        if encoded is not None:
            code = int(encoded, 16)
            return chr(code) if code <= 0x10FFFF else "\ufffd"
        return match.group(4)
    return _ESCAPE.sub(replace, value[1:-1])


def _tokens(source):
    line = 1
    pos = 0
    tokens = []
    while pos < len(source):
        m = _TOKEN.match(source, pos)
        if not m:
            pos += 1
            continue
        kind, value = m.lastgroup, m.group()
        start = line
        line += value.count("\n")
        pos = m.end()
        if kind in {"space", "comment"}:
            continue
        if kind == "string" or kind == "template" and "${" not in value:
            kind, value = "string", _unquote(value)
        tokens.append((kind, value, start))
    return tokens


def dependencies(source):
    """Yield (specifier or None for unresolved call, line), without executing JS."""
    tokens = _tokens(source)
    def val(i):
        return tokens[i][1] if i < len(tokens) else ""
    def literal(i):
        return tokens[i][1] if i < len(tokens) and tokens[i][0] == "string" else None
    for i, (kind, word, line) in enumerate(tokens):
        if kind != "word" or word not in {"import", "require", "export"}:
            continue
        if i and val(i - 1) == ".":
            continue
        if word in {"import", "require"} and val(i + 1) == "(":
            spec = literal(i + 2)
            yield (spec if val(i + 3) in {")", ","} else None), line
        elif word == "import" and literal(i + 1) is not None:
            yield literal(i + 1), line
        elif word == "import" and val(i + 1) != "." or word == "export" and val(i + 1) in {"{", "*", "type"}:
            # Only inspect the declaration, not following statements. A named
            # local export has no source; the closing brace is followed by from.
            for j in range(i + 1, len(tokens)):
                if val(j) in {";", "import", "export", "="}:
                    break
                if tokens[j][0] == "word" and val(j) == "from" and literal(j + 1) is not None:
                    yield literal(j + 1), line
                    break
                if word == "export" and val(j) == "}" and val(j + 1) != "from":
                    break



def violations(src):
    src = Path(src)
    if not src.is_dir():
        raise ValueError(f"not a source directory: {src}")
    found = []
    for path in sorted(src.rglob("*")):
        if path.suffix not in {".ts", ".tsx"} or not path.is_file():
            continue
        rel = path.relative_to(src)
        if "node_modules" in rel.parts or rel.parts[0] not in {"chat", "models", "platform", "visual"}:
            continue
        area = rel.parts[0]
        for spec, line in dependencies(path.read_text(encoding="utf-8")):
            if spec is None:
                continue
            if spec.startswith("."):
                resolved = posixpath.normpath(posixpath.join(rel.parent.as_posix(), spec))
                if resolved in {"main", "main.tsx", "main.ts", "main.js", "main.jsx"}:
                    found.append((rel.as_posix(), line, spec, "main ownership"))
            if area in {"models", "visual"} and (spec == "@tauri-apps" or spec.startswith("@tauri-apps/") or spec == "tauri" or spec.startswith("tauri/")):
                found.append((rel.as_posix(), line, spec, "Tauri ownership"))
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("src", nargs="?", type=Path,
                        default=Path(__file__).resolve().parents[2] / "apps/desktop/src")
    args = parser.parse_args(argv)
    try:
        problems = violations(args.src)
    except (OSError, UnicodeError, ValueError) as error:
        print(f"{args.src}: {error}")
        return 1
    for path, line, spec, rule in problems:
        print(f"{path}:{line}: {rule}: {spec}")
    if problems:
        return 1
    print(f"{args.src}: desktop ownership PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
