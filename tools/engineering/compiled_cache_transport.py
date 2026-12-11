"""Quarantined cross-revision compiled target transport. Never restores or executes files."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import zipfile

HEX40 = re.compile(r"[0-9a-f]{40}\Z")
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
MAX_BYTES = 2 * 1024**3

def digest_file(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def make_archive(target, archive, source_sha, mode):
    if not HEX40.fullmatch(source_sha) or mode not in ("cpu", "vulkan"):
        raise ValueError("bad source identity")
    raw = Path(target)
    if raw.is_symlink():
        raise ValueError("symlink target root")
    root = raw.resolve(strict=True)
    if not root.is_dir():
        raise ValueError("invalid target directory")
    files = sorted(p for p in root.rglob("*") if p.is_file() or p.is_symlink())
    if not files:
        raise ValueError("empty compiled target")
    archive = Path(archive)
    archive.parent.mkdir(parents=True, exist_ok=True)
    total = 0
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_STORED) as out:
        for p in files:
            if p.is_symlink() or not p.resolve().is_relative_to(root):
                raise ValueError("symlink / escape in compiled target")
            rel = p.relative_to(root).as_posix()
            if not rel or rel.startswith("/") or ".." in rel.split("/"):
                raise ValueError("invalid archive entry")
            total += p.stat().st_size
            if total > MAX_BYTES:
                raise ValueError("compiled target exceeds experimental limit")
            out.write(p, rel)
    return {"schema": 1, "source_sha": source_sha, "mode": mode,
            "artifact_sha256": digest_file(archive),
            "target_relative_path": "quarantine/native-target.zip",
            "trusted_build": False, "tests_passed": False}

def inspect_archive(archive, *, max_bytes=MAX_BYTES):
    with zipfile.ZipFile(archive, "r") as bundle:
        names = set()
        total = 0
        for item in bundle.infolist():
            name = item.filename
            if (not name or name.startswith(("/", "\\")) or "\\" in name
                    or ":" in name or any(part in ("", ".", "..") for part in name.split("/"))
                    or name in names):
                raise ValueError("unsafe archive member")
            names.add(name)
            total += item.file_size
            if total > max_bytes:
                raise ValueError("archive exceeds experimental size limit")
            kind = (item.external_attr >> 16) & 0o170000
            if kind not in (0, 0o100000, 0o040000):
                raise ValueError("archive contains non-regular file")
        if not names:
            raise ValueError("empty archive")
    return {"files": len(names), "uncompressed_bytes": total}

def provenance(source_sha, archive_sha256, run_id, job):
    if not HEX40.fullmatch(source_sha) or not HEX64.fullmatch(archive_sha256):
        raise ValueError("invalid provenance digests")
    if not isinstance(run_id, str) or not run_id.isdecimal() or int(run_id) <= 0:
        raise ValueError("invalid run ID")
    if job != "source":
        raise ValueError("invalid producer job")
    return {"schema": 1, "source_sha": source_sha,
            "artifact_sha256": archive_sha256, "github_run_id": run_id,
            "producer_job": job, "trusted_build": False}

def verify_provenance(record, manifest, *, run_id, source_sha):
    if not isinstance(record, dict) or set(record) != {
        "schema", "source_sha", "artifact_sha256", "github_run_id",
        "producer_job", "trusted_build"}:
        raise ValueError("invalid provenance fields")
    expected = provenance(source_sha, manifest["artifact_sha256"], run_id, "source")
    if record != expected:
        raise ValueError("provenance mismatch")
    return {"same_run_provenance_checked": True, "provenance_trusted": False}

def observe(manifest_path, archive, source_sha, mode):
    from compiled_cache_experiment import validate_artifact
    manifest = json.loads(Path(manifest_path).read_text(encoding="utf-8"))
    integrity = validate_artifact(manifest, archive,
                                  expected_source_sha=source_sha, expected_mode=mode)
    return {"status": "INTEGRITY_ONLY_NO_RESTORE", "source_sha": source_sha,
            "mode": mode, "archive": inspect_archive(archive), **integrity}

def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("cpu", "vulkan"), required=True)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--provenance", type=Path, required=True)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--output", type=Path)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--pack-target", type=Path)
    group.add_argument("--inspect", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.pack_target is not None:
            result = make_archive(args.pack_target, args.archive, args.source_sha, args.mode)
            args.manifest.parent.mkdir(parents=True, exist_ok=True)
            args.manifest.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            record = provenance(args.source_sha, result["artifact_sha256"], args.run_id, "source")
            args.provenance.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        else:
            result = observe(args.manifest, args.archive, args.source_sha, args.mode)
            manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
            record = json.loads(args.provenance.read_text(encoding="utf-8"))
            result.update(verify_provenance(record, manifest, run_id=args.run_id,
                                             source_sha=args.source_sha))
        if args.output:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(result, sort_keys=True), flush=True)
        return 0
    except (OSError, ValueError, RuntimeError, zipfile.BadZipFile, json.JSONDecodeError) as exc:
        print("FAIL CLOSED: " + str(exc), file=sys.stderr)
        return 1

if __name__ == "__main__":
    sys.exit(main())
