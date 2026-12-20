"""Report the exact changed-path scope between two Git commit objects.

Usage: python desktop_diff.py BASE_SHA HEAD_SHA
"""

import argparse
import json
import re
import subprocess
import sys

FULL_SHA = re.compile(r"[0-9a-fA-F]{40}\Z")


def changed_paths(base: str, head: str) -> list[dict[str, object]]:
    """Use Git's NUL-separated name/status format; report renames as D + A."""
    for value in (base, head):
        if not FULL_SHA.fullmatch(value):
            raise ValueError("base and head must be full 40-character commit SHAs")

    command = ["git", "diff", "--no-renames", "--name-status", "-z", base, head, "--"]
    result = subprocess.run(command, capture_output=True, check=True)
    parts = result.stdout.split(b"\0")
    if parts[-1:] != [b""]:
        raise ValueError("malformed NUL-delimited git diff output")
    changes: list[dict[str, object]] = []
    for index in range(0, len(parts) - 1, 2):
        if index + 1 >= len(parts) - 1:
            raise ValueError("malformed git diff name/status record")
        status = parts[index].decode("ascii")
        if not status or status[0] not in "ACDMRTUXB" or len(status) != 1:
            raise ValueError(f"unexpected git diff status: {status!r}")
        path = parts[index + 1].decode("utf-8", errors="surrogateescape")
        changes.append({"path": path, "deleted": status == "D"})
    return changes


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", help="full base commit SHA")
    parser.add_argument("head", help="full head commit SHA")
    args = parser.parse_args(argv)
    try:
        paths = changed_paths(args.base, args.head)
    except (ValueError, subprocess.CalledProcessError, OSError) as exc:
        print(f"desktop_diff: {exc}", file=sys.stderr)
        return 2
    print(json.dumps({"paths": paths}, ensure_ascii=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
