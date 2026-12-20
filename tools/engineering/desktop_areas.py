"""Report Desktop areas affected by newline-delimited repository paths on stdin.

This is a read-only classifier: it never invokes build or diagnostic commands.
"""

import json
import sys
from pathlib import PurePosixPath

PREFIXES = (
    ("apps/desktop/src/chat/", "chat"),
    ("apps/desktop/src/models/", "models"),
    ("apps/desktop/src/platform/", "platform"),
    ("apps/desktop/src/visual/", "visual"),
    ("packages/visual/skin/", "skin"),
)


def classify(paths: list[str]) -> dict[str, object]:
    """Return sorted, unique known areas and whether a full check is required."""
    areas: set[str] = set()
    full = not paths
    for path in paths:
        # Strictly accept repository-relative POSIX paths, not normalized paths
        # that could conceal traversal or an unmatched source location.
        if (
            not path
            or "\\" in path
            or path.startswith("/")
            or any(part in ("", ".", "..") for part in path.split("/"))
            or PurePosixPath(path).name == "main.tsx"
        ):
            full = True
            continue
        area = next((name for prefix, name in PREFIXES if path.startswith(prefix)), None)
        if area is None:
            full = True
        else:
            areas.add(area)
    return {"areas": sorted(areas), "full": full}


def main() -> None:
    paths = sys.stdin.read().splitlines()
    print(json.dumps(classify(paths), ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
