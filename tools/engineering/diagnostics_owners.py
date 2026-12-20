"""Static check of the Tauri diagnostic command owners in Desktop source.

Usage: python diagnostics_owners.py [PATH_TO_SRC]

This scanner reads TypeScript sources only. It never imports or executes them.
"""

import argparse
from pathlib import Path
import re
import sys

COMMANDS = ("read_status", "read_hardware")
EXPECTED_OWNER = Path("platform/diagnostics.ts")
# A command name must appear as a string argument to a Tauri invoke call, not
# merely in a comment, import declaration, or an arbitrary message.
INVOKE = re.compile(r"\binvoke\s*(?:<[^;()]*?>\s*)?\(\s*(['\"])(read_status|read_hardware)\1\s*(?=[,)])", re.DOTALL)


def mask_non_code(source: str) -> str:
    """Hide comments and example strings, retaining only exact command literals.

    This lexical check targets direct invoke calls with static command names.
    It does not resolve aliases or evaluate template substitutions.
    """
    literal_start = 0
    out = list(source)
    i = 0
    state = "code"
    while i < len(source):
        c = source[i]
        following = source[i + 1] if i + 1 < len(source) else ""
        if state == "code":
            if c in "'\"`":
                state = c
                literal_start = i
            elif c == "/" and following == "/":
                out[i] = out[i + 1] = " "
                i += 2
                state = "line"
                continue
            elif c == "/" and following == "*":
                out[i] = out[i + 1] = " "
                i += 2
                state = "block"
                continue
        elif state == "line":
            if c == "\n":
                state = "code"
            else:
                out[i] = " "
        elif state == "block":
            if c == "*" and following == "/":
                out[i] = out[i + 1] = " "
                i += 2
                state = "code"
                continue
            if c != "\n":
                out[i] = " "
        elif state in ("'", '"', "`"):
            if c == "\\" and i + 1 < len(source):
                i += 2
                continue
            if c == state:
                if source[literal_start + 1:i] not in COMMANDS:
                    out[literal_start:i + 1] = " " * (i + 1 - literal_start)
                state = "code"
        i += 1
    return "".join(out)


def inspect_owners(src: Path) -> list[str]:
    """Return explanatory errors for absent, duplicate or moved commands."""
    if not src.is_dir():
        return [f"Desktop src directory does not exist: {src}"]
    found: dict[str, list[str]] = {command: [] for command in COMMANDS}
    for path in sorted(src.rglob("*")):
        if not path.is_file() or path.suffix not in (".ts", ".tsx"):
            continue
        relative = path.relative_to(src)
        if "node_modules" in relative.parts:
            continue
        source = mask_non_code(path.read_text(encoding="utf-8"))
        for match in INVOKE.finditer(source):
            found[match.group(2)].append(relative.as_posix())
    errors = []
    for command in COMMANDS:
        owners = found[command]
        if not owners:
            errors.append(f"{command}: missing (expected {EXPECTED_OWNER.as_posix()})")
        if len(owners) > 1:
            errors.append(f"{command}: duplicate ({len(owners)} occurrences: {', '.join(owners)})")
        for owner in owners:
            if owner != EXPECTED_OWNER.as_posix():
                errors.append(f"{command}: moved to {owner} (expected {EXPECTED_OWNER.as_posix()})")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    default_src = Path(__file__).resolve().parents[2] / "apps" / "desktop" / "src"
    parser.add_argument("src", nargs="?", type=Path, default=default_src)
    args = parser.parse_args(argv)
    try:
        errors = inspect_owners(args.src)
    except (OSError, UnicodeError) as exc:
        print(f"FAIL diagnostic command owners: {exc}", file=sys.stderr)
        return 1
    if errors:
        for error in errors:
            print(f"FAIL diagnostic command owners: {error}", file=sys.stderr)
        return 1
    print("PASS diagnostic command owners: read_status and read_hardware in platform/diagnostics.ts")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
