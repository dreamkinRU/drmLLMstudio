"""Local metadata preflight tests; NOT proof of Windows launch security."""
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from dataclasses import replace

from trust_manifest import (
    load_trusted_policy, load_approved_release, Component, VerifiedRelease,
    TrustedReleasePolicy,
)
from staging_preflight import stage_candidate

COMMIT = "a" * 40
NOW = datetime(2026, 12, 12, tzinfo=timezone.utc)
SBOM = b'{"bomFormat":"CycloneDX","specVersion":"1.5","components":[]}'


def digest(value):
    return hashlib.sha256(value).hexdigest()


def artifact(name, data):
    return {"name": name, "bytes": len(data), "sha256": digest(data)}


def manifest():
    return {"schema": 1, "release_id": "r1-candidate", "source_commit": COMMIT,
            "build_id": "reference-ci", "worker": artifact("drm-llama-worker.exe", b"worker"),
            "model": artifact("model.gguf", b"model"), "dlls": [],
            "sbom_sha256": digest(SBOM), "expires_utc": "2026-12-13T00:00:00Z"}


def policy_payload(manifest_sha, **changes):
    record = {"schema": 1, "source_commit": COMMIT,
              "approved_manifests": [manifest_sha], "revoked_manifests": [],
              "expires_utc": "2026-12-13T00:00:00Z",
              "revocation_checked_utc": "2026-12-12T00:00:00Z",
              "revocation_fresh_until_utc": "2026-12-13T00:00:00Z"}
    record.update(changes)
    return record


def encoded(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def trusted(manifest_sha, *, payload=None, policy_digest=None, now=NOW):
    data = encoded(payload if payload is not None else policy_payload(manifest_sha))
    # This digest is test-only. Production MUST pin it independently in the host.
    return load_trusted_policy(data, trusted_policy_sha256=policy_digest or digest(data),
                               expected_source_commit=COMMIT, now_utc=now)


def approved(data=None, *, sbom=SBOM, policy=None, now=NOW):
    data = data if data is not None else encoded(manifest())
    pol = policy if policy is not None else trusted(digest(data), now=now)
    return load_approved_release(data, policy=pol, sbom_bytes=sbom, now_utc=now)


class TrustTests(unittest.TestCase):
    def test_pinned_release(self):
        release = approved()
        self.assertEqual(release.worker.name, "drm-llama-worker.exe")
        self.assertEqual(release.build_id, "reference-ci")
        self.assertEqual(release.sbom_sha256, digest(SBOM))
        self.assertEqual(len(release.policy_sha256), 64)

    def test_cannot_construct_verified_release(self):
        fields = {"release_id": "fake", "source_commit": COMMIT,
                  "build_id": "fake", "worker": Component("x", 1, "a"*64),
                  "model": Component("y", 1, "b"*64), "dlls": (),
                  "sbom_sha256": digest(SBOM), "approved_manifest_sha256": "a"*64,
                  "expires_utc": NOW, "policy_sha256": "c"*64}
        with self.assertRaises((TypeError, PermissionError)):
            VerifiedRelease(**fields)
        with self.assertRaises(PermissionError):
            VerifiedRelease(_issuer=object(), **fields)
        with self.assertRaises((TypeError, PermissionError)):
            TrustedReleasePolicy(source_commit=COMMIT, approved_manifests=frozenset(),
                                 revoked_manifests=frozenset(), policy_sha256="a"*64,
                                 expires_utc=NOW, revocation_checked_utc=NOW,
                                 revocation_fresh_until_utc=NOW)
        with self.assertRaises((TypeError, PermissionError)):
            replace(approved(), release_id="forged")

    def test_unapproved_mutation(self):
        data = encoded(manifest())
        with self.assertRaisesRegex(ValueError, "unapproved"):
            load_approved_release(data + b" ", policy=trusted(digest(data)), sbom_bytes=SBOM, now_utc=NOW)

    def test_duplicate_keys(self):
        data = encoded(manifest()).replace(b'"schema":1', b'"schema":1,"schema":1')
        with self.assertRaisesRegex(ValueError, "duplicate"):
            approved(data)

    def test_expired_manifest(self):
        payload = manifest(); payload["expires_utc"] = "2026-12-11T00:00:00Z"
        with self.assertRaisesRegex(ValueError, "expired"):
            approved(encoded(payload))

    def test_traversal_and_duplicate_dll(self):
        obj = manifest(); obj["dlls"] = [artifact("../evil.dll", b"foo")]
        with self.assertRaises(ValueError):
            approved(encoded(obj))
        obj["dlls"] = [artifact("X.dll", b"x"), artifact("x.DLL", b"y")]
        with self.assertRaisesRegex(ValueError, "duplicate DLL"):
            approved(encoded(obj))

    def test_model_metadata_over_4gib(self):
        obj = manifest(); obj["model"]["bytes"] = 5 * 1024**3
        self.assertEqual(approved(encoded(obj)).model.bytes, 5 * 1024**3)

    def test_reject_self_approved_policy_mutation(self):
        data = encoded(manifest())
        anchor = encoded(policy_payload(digest(data)))
        mutated = encoded(policy_payload(digest(data), expires_utc="2026-12-14T00:00:00Z"))
        with self.assertRaisesRegex(ValueError, "unapproved policy"):
            load_trusted_policy(mutated, trusted_policy_sha256=digest(anchor),
                                expected_source_commit=COMMIT, now_utc=NOW)

    def test_missing_policy_is_rejected(self):
        with self.assertRaisesRegex(TypeError, "trusted policy required"):
            load_approved_release(encoded(manifest()), policy=None, sbom_bytes=SBOM, now_utc=NOW)

    def test_empty_approval(self):
        with self.assertRaisesRegex(ValueError, "empty or revoked approval"):
            trusted(digest(encoded(manifest())), payload=policy_payload(digest(encoded(manifest())), approved_manifests=[]))

    def test_revoked_approval(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "empty or revoked approval"):
            trusted(sha, payload=policy_payload(sha, revoked_manifests=[sha]))

    def test_revocation_freshness_stale(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "expired policy or stale revocation"):
            trusted(sha, payload=policy_payload(sha, revocation_fresh_until_utc="2026-12-11T23:59:59Z"))

    def test_revocation_future_checked_rejected(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "expired policy or stale revocation"):
            trusted(sha, payload=policy_payload(sha, revocation_checked_utc="2026-12-12T00:00:01Z"))

    def test_revocation_freshness_window_bounded(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "freshness window"):
            trusted(sha, payload=policy_payload(sha, revocation_fresh_until_utc="2026-12-13T00:00:01Z"))

    def test_policy_source_commit_binding(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "source commit mismatch"):
            trusted(sha, payload=policy_payload(sha, source_commit="f"*40))

    def test_policy_expiry(self):
        sha = digest(encoded(manifest()))
        with self.assertRaisesRegex(ValueError, "expired policy"):
            trusted(sha, payload=policy_payload(sha, expires_utc="2026-12-11T00:00:00Z"))

    def test_sbom_artifact_mismatch(self):
        with self.assertRaisesRegex(ValueError, "SBOM artifact digest mismatch"):
            approved(sbom=SBOM+b" ")

    def test_sbom_artifact_missing(self):
        with self.assertRaisesRegex(ValueError, "invalid SBOM artifact"):
            approved(sbom=b"")

    def test_policy_freshness_rechecked_before_use(self):
        data = encoded(manifest()); pol = trusted(digest(data))
        with self.assertRaisesRegex(ValueError, "policy expired or revocation stale"):
            approved(data, policy=pol, now=datetime(2026,12,13,tzinfo=timezone.utc))

    def test_duplicate_policy_keys(self):
        sha = digest(encoded(manifest()))
        data=encoded(policy_payload(sha)).replace(b'"schema":1', b'"schema":1,"schema":1')
        with self.assertRaisesRegex(ValueError, "duplicate"):
            load_trusted_policy(data, trusted_policy_sha256=digest(data),
                                expected_source_commit=COMMIT, now_utc=NOW)


class StageTests(unittest.TestCase):
    def sources(self, parent):
        src = parent / "source"; src.mkdir()
        paths = {"drm-llama-worker.exe": src / "drm-llama-worker.exe", "model.gguf": src / "model.gguf"}
        paths["drm-llama-worker.exe"].write_bytes(b"worker")
        paths["model.gguf"].write_bytes(b"model")
        return paths

    def test_exclusive_staging(self):
        with TemporaryDirectory() as tmp:
            parent=Path(tmp); paths=self.sources(parent); root=parent/"new"
            proof=stage_candidate(approved(), paths, root)
            self.assertEqual(set(proof.verified_components),set(paths))
            with self.assertRaises(FileExistsError):
                stage_candidate(approved(),paths,root)

    def test_changed_source_fails_without_stale_directory(self):
        with TemporaryDirectory() as tmp:
            parent=Path(tmp); paths=self.sources(parent); root=parent/"new"
            paths["model.gguf"].write_bytes(b"alter")
            with self.assertRaisesRegex(ValueError,"digest mismatch"):
                stage_candidate(approved(),paths,root)
            self.assertFalse(root.exists())

    def test_symlink_source_is_rejected(self):
        with TemporaryDirectory() as tmp:
            parent=Path(tmp); paths=self.sources(parent); root=parent/"new"
            fake=parent/"fake"; fake.symlink_to(paths["model.gguf"]); paths["model.gguf"]=fake
            with self.assertRaisesRegex(ValueError,"reparse point"):
                stage_candidate(approved(),paths,root)
            self.assertFalse(root.exists())

    def test_case_colliding_components_denied_before_creation(self):
        from types import SimpleNamespace
        from unittest.mock import patch
        import staging_preflight
        with TemporaryDirectory() as tmp:
            parent = Path(tmp); paths = self.sources(parent)
            release = approved()
            shadow = SimpleNamespace(name="MODEL.GGUF", bytes=1, sha256="a"*64)
            fake = SimpleNamespace(worker=release.worker, model=release.model, dlls=(shadow,))
            with patch.object(staging_preflight, "VerifiedRelease", SimpleNamespace):
                with self.assertRaisesRegex(ValueError, "ambiguous component inventory"):
                    stage_candidate(fake, {**paths, shadow.name: parent/"unused"}, parent/"new")
            self.assertFalse((parent/"new").exists())

    def test_unapproved_or_incomplete_inventory(self):
        with TemporaryDirectory() as tmp:
            parent=Path(tmp); paths=self.sources(parent); root=parent/"new"
            with self.assertRaisesRegex(ValueError,"inventory mismatch"):
                stage_candidate(approved(),{"model.gguf":paths["model.gguf"]},root)
            self.assertFalse(root.exists())


if __name__ == "__main__":
    unittest.main()
