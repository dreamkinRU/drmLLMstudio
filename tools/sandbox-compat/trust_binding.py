"""Bind externally anchored release metadata to Windows pre-launch staging.

This produces scoped evidence, NOT a permission to execute a worker. Actual
production admission must use a native, unforgeable boundary and verify the
same handles/identities before CreateProcessW and DLL loading.
"""
from __future__ import annotations

from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
import hashlib
import hmac
import os
import shutil

from staging_preflight import stage_candidate
from trust_manifest import load_trusted_policy, load_approved_release
from windows_staging import pin_inventory, FileIdentity


@dataclass(frozen=True)
class PinnedReleaseEvidence:
    release_id: str
    build_id: str
    source_commit: str
    manifest_sha256: str
    policy_sha256: str
    # Extract exclusively from an externally approved release manifest, never
    # from arbitrary user paths or a worker-provided self-declared digest.
    worker_sha256: str
    model_sha256: str
    dll_sha256: tuple[tuple[str, str], ...]
    identities: tuple[FileIdentity, ...]
    acl_identities: tuple[tuple[str, FileIdentity], ...]
    root: Path


def verify_release_metadata(policy_bytes: bytes, manifest_bytes: bytes,
                            sbom_bytes: bytes, *, trusted_policy_sha256: str,
                            expected_source_commit: str, now_utc: datetime):
    """No self-approved digest, no optional revocation data or source substitution."""
    policy = load_trusted_policy(policy_bytes,
        trusted_policy_sha256=trusted_policy_sha256,
        expected_source_commit=expected_source_commit,
        now_utc=now_utc)
    release = load_approved_release(manifest_bytes, policy=policy,
                                    sbom_bytes=sbom_bytes, now_utc=now_utc)
    return policy, release


@contextmanager
def stage_and_pin_release(policy_bytes: bytes, manifest_bytes: bytes,
                          sbom_bytes: bytes, sources, root, *, trusted_policy_sha256,
                          expected_source_commit, now_utc):
    """Fail closed outside Windows. No ACL changes or process execution.

    This scope intentionally does not auto-clean after an error: another caller
    might have granted ACLs or started a process. Quarantine ownership remains
    with the trusted host until Job-wide exit and verified ACL rollback.
    """
    if os.name != 'nt':
        raise OSError('native Windows verified staging required')
    policy, release = verify_release_metadata(
        policy_bytes, manifest_bytes, sbom_bytes,
        trusted_policy_sha256=trusted_policy_sha256,
        expected_source_commit=expected_source_commit, now_utc=now_utc)
    stage = stage_candidate(release, sources, Path(root))
    components = (release.worker, release.model, *release.dlls)
    with pin_inventory(stage.root, components, with_acl_identities=True) as pins:
        evidence = PinnedReleaseEvidence(
            release_id=release.release_id, build_id=release.build_id,
            source_commit=release.source_commit,
            manifest_sha256=release.approved_manifest_sha256,
            policy_sha256=policy.policy_sha256,
            worker_sha256=release.worker.sha256, model_sha256=release.model.sha256,
            dll_sha256=tuple((item.name, item.sha256) for item in release.dlls),
            identities=pins.component_identities,
            acl_identities=pins.acl_identities, root=stage.root)
        yield evidence
    # No automatic deletion: it would be unsafe after ACL/profile/process effects.
    # The privileged owner must explicitly perform verified teardown.
