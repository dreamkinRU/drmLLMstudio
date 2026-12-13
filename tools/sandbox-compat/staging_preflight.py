"""Fail-closed, temporary staging preflight. NOT a Windows launch permit.

No ACL grants, profile installation or process launches occur here. Real
immutable staging still needs Windows handle/volume/file-ID pinning and a
transactional ACL journal implemented in the production native adapter.
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import shutil
import stat

from trust_manifest import Component, VerifiedRelease


@dataclass(frozen=True)
class StagingEvidence:
    root: Path
    release_id: str
    verified_components: tuple[str, ...]


def _no_reparse(path: Path) -> None:
    if not path.is_absolute():
        raise ValueError("absolute path required")
    for p in (path, *path.parents):
        info = p.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & 0x400:
            raise ValueError("reparse point in staging ancestry")


def _digest_file(path: Path, expected: Component) -> None:
    _no_reparse(path)
    info = path.stat()
    if not stat.S_ISREG(info.st_mode) or info.st_size != expected.bytes:
        raise ValueError("component size/type mismatch")
    with path.open("rb") as stream:
        sha = hashlib.file_digest(stream, "sha256").hexdigest()
    if sha != expected.sha256:
        raise ValueError("component digest mismatch")


def stage_candidate(release: VerifiedRelease, sources: dict[str, Path], root: Path) -> StagingEvidence:
    """Create a fresh, verified disposable staging tree; never authorize run.

    ``sources`` is supplied by the privileged host. There is deliberately no
    permission/ACL manipulation or automatic promotion to launch permissions.
    """
    if not isinstance(release, VerifiedRelease):
        raise TypeError("verified release required")
    expected = (release.worker, release.model, *release.dlls)
    if set(sources) != {item.name for item in expected}:
        raise ValueError("component inventory mismatch")
    if len({item.name.casefold() for item in expected}) != len(expected):
        raise ValueError("ambiguous component inventory")
    root = Path(root)
    _no_reparse(root.parent)
    # Reject an existing root atomically. No recursive deletion of caller data.
    root.mkdir(exist_ok=False)
    try:
        for name in ("ro", "rw"):
            (root / name).mkdir(exist_ok=False)
        for item in expected:
            source = Path(sources[item.name])
            _digest_file(source, item)
            target = root / "ro" / item.name
            with source.open("rb") as src, target.open("xb") as dst:
                shutil.copyfileobj(src, dst, length=64 * 1024)
                dst.flush()
                os.fsync(dst.fileno())
            _digest_file(target, item)
        return StagingEvidence(root, release.release_id, tuple(item.name for item in expected))
    except BaseException:
        # This tree was exclusively created here. No ACL was ever granted.
        shutil.rmtree(root)
        raise
