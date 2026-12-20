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
_REGEX = re.compile(r"/(?:\\[\s\S]|\[(?:\\[\s\S]|[^\]\\])*\]|[^/\\\[\n])+/[a-zA-Z]*")
_REGEX_PRECEDERS = {"return", "typeof", "case", "in", "of", "new", "delete",
                    "void", "instanceof", "do", "else", "yield", "await", "throw"}


def _regex_allowed(prev):
    if prev is None:
        return True
    kind, value = prev
    if kind in {"string", "template", "regex"}:
        return False
    if kind == "word":
        return value in _REGEX_PRECEDERS
    if kind == "punct":
        return value not in {")", "]", "}"}
    return True


def _jsx_tag_end(source, pos):
    quote = None
    i = pos + 1
    while i < len(source):
        ch = source[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
        elif ch in {"'", '"', "`"}:
            quote = ch
        elif ch == ">":
            return i + 1
        i += 1
    return len(source)


def _unquote(value):
    def replace(match):
        encoded = next((x for x in match.groups()[:3] if x is not None), None)
        if encoded is not None:
            code = int(encoded, 16)
            return chr(code) if code <= 0x10FFFF else "\ufffd"
        return match.group(4)
    return _ESCAPE.sub(replace, value[1:-1])


def _tokens(source, jsx=False):
    line = 1
    pos = 0
    tokens = []
    prev = None
    while pos < len(source):
        if source[pos] == "/" and pos + 1 < len(source) and source[pos + 1] not in {"/", "*"} and _regex_allowed(prev):
            m = _REGEX.match(source, pos)
            if m:
                start = line
                line += m.group().count("\n")
                pos = m.end()
                tokens.append(("regex", m.group(), start))
                prev = ("regex", m.group())
                continue
        if jsx and source[pos] == "<" and pos + 1 < len(source) and (source[pos + 1].isalpha() or source[pos + 1] in {"/", ">"}):
            end = _jsx_tag_end(source, pos)
            tag = source[pos:end]
            line += tag.count("\n")
            pos = end
            prev = ("punct", ">")
            if not tag.endswith("/>"):
                stop = pos
                while stop < len(source) and source[stop] not in {"<", "{", "\n"}:
                    stop += 1
                line += source[pos:stop].count("\n")
                pos = stop
            continue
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
        prev = (kind, value)
    return tokens


def dependencies(source, jsx=False):
    """Yield (specifier or None for unresolved call, line), without executing JS."""
    tokens = _tokens(source, jsx)
    def val(i):
        return tokens[i][1] if i < len(tokens) else ""
    def literal(i):
        return tokens[i][1] if i < len(tokens) and tokens[i][0] == "string" else None
    i = 0
    while i < len(tokens):
        kind, word, line = tokens[i]
        if kind != "word" or word not in {"import", "require", "export"}:
            i += 1
            continue
        if i and val(i - 1) == ".":
            i += 1
            continue
        if word in {"import", "require"} and val(i + 1) == "(":
            spec = literal(i + 2)
            yield (spec if val(i + 3) in {")", ","} else None), line
            i += 1
        elif word == "import" and literal(i + 1) is not None:
            yield literal(i + 1), line
            i += 2
        elif word == "import" and val(i + 1) != "." or word == "export" and val(i + 1) in {"{", "*", "type"}:
            # Only inspect the declaration, not following statements. Alias
            # words such as `import`/`export` inside a braced clause are not
            # new statements; the closing brace of a local export is followed
            # by something other than from.
            depth = 0
            j = i + 1
            while j < len(tokens):
                value = val(j)
                if value in {"{", "("}:
                    depth += 1
                elif value in {"}", ")"}:
                    depth -= 1
                if depth <= 0 and (value in {";", "="} or tokens[j][0] == "word" and value in {"import", "export"}):
                    break
                if tokens[j][0] == "word" and value == "from" and literal(j + 1) is not None:
                    yield literal(j + 1), line
                    break
                if word == "export" and value == "}" and depth <= 0 and val(j + 1) != "from":
                    break
                j += 1
            i = min(j + 1, len(tokens))
        else:
            i += 1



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
        for spec, line in dependencies(path.read_text(encoding="utf-8"), jsx=path.suffix == ".tsx"):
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
