"""Read-only lexical dependency check for the standalone Skin Engine.

Recognizes literal static imports, re-exports, import() and require().
Comments and quoted examples aren't code. Nonliteral import()/require()
are reported conservatively; this is not a full ECMAScript parser (in
particular, computed aliases and code inside template interpolations
are outside its coverage).
"""
import argparse
import re
from pathlib import Path, PurePosixPath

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
        elif word == "import" and val(i + 1) != "." or word == "export" and val(i + 1) in {"{", "*"}:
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


def _forbidden(specifier):
    if specifier is None:
        return True
    lower = specifier.lower().replace("\\", "/")
    parts = PurePosixPath(lower).parts
    root = lower.split("/", 1)[0]
    return root in {"react", "react-dom", "react-native", "tauri", "@tauri-apps"} or (
        "apps" in parts or lower.startswith("@/desktop/") or root == "desktop"
    )


def inspect(path):
    source = Path(path).read_text(encoding="utf-8")
    return [(line, spec) for spec, line in dependencies(source) if _forbidden(spec)]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", type=Path, default=Path(__file__).resolve().parents[2] / "packages/visual/skin/engine.mjs")
    args = parser.parse_args(argv)
    try:
        problems = inspect(args.path)
    except (OSError, UnicodeError) as error:
        print(f"{args.path}: {error}")
        return 1
    for line, spec in problems:
        print(f"{args.path}:{line}: forbidden dependency {spec if spec is not None else '<unresolved>'}")
    if problems:
        return 1
    print(f"{args.path}: skin boundary PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
