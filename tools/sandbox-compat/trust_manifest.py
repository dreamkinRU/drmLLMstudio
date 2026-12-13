"""Trusted policy and release metadata preflight; NOT launch authorization.

The trusted_policy_sha256 is an external, authenticated host anchor. Computing
it from incoming policy bytes is only valid for local unit tests. Python
constructors are not cross-process security boundaries. No signature, ACL,
Windows file-identity or launch permit is implemented here.
"""
from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import hmac
import json
import re

_HEX = re.compile(r"[0-9a-f]{64}\Z")
_COMMIT = re.compile(r"[0-9a-f]{40}\Z")
_ID = re.compile(r"[A-Za-z0-9._-]{1,96}\Z")
_DLL = re.compile(r"[A-Za-z0-9._-]+\.dll\Z", re.IGNORECASE)
_MAX_MANIFEST_BYTES = 64 * 1024
_MAX_POLICY_BYTES = 64 * 1024
_MAX_SBOM_BYTES = 16 * 1024 * 1024
_MAX_REVOCATION_AGE_SECONDS = 24 * 60 * 60
_RELEASE_ISSUER = object()
_POLICY_ISSUER = object()


@dataclass(frozen=True)
class Component:
    name: str
    bytes: int
    sha256: str


@dataclass(frozen=True, init=False)
class VerifiedRelease:
    """Python metadata preflight, not an unforgeable security capability.

    The restricted constructor prevents accidental direct construction,
    but Python reflection/private names must not be trusted as an OS boundary.
    """
    release_id: str
    source_commit: str
    build_id: str
    worker: Component
    model: Component
    dlls: tuple[Component, ...]
    sbom_sha256: str
    approved_manifest_sha256: str
    expires_utc: datetime
    policy_sha256: str

    def __init__(self, *, _issuer: object, release_id: str,
                 source_commit: str, build_id: str, worker: Component,
                 model: Component, dlls: tuple[Component, ...],
                 sbom_sha256: str, approved_manifest_sha256: str,
                 expires_utc: datetime, policy_sha256: str):
        if _issuer is not _RELEASE_ISSUER:
            raise PermissionError("VerifiedRelease must be issued by trusted policy loader")
        for name, value in locals().copy().items():
            if name not in ("self", "_issuer", "__class__"):
                object.__setattr__(self, name, value)


@dataclass(frozen=True, init=False)
class TrustedReleasePolicy:
    """Policy validated against an *external* trusted policy digest.

    This proves a digest match only. The caller must independently authenticate
    the expected digest (e.g. pinned in a trusted host binary or approved store).
    """
    source_commit: str
    approved_manifests: frozenset[str]
    revoked_manifests: frozenset[str]
    policy_sha256: str
    expires_utc: datetime
    revocation_checked_utc: datetime
    revocation_fresh_until_utc: datetime

    def __init__(self, *, _issuer: object, source_commit: str,
                 approved_manifests: frozenset[str], revoked_manifests: frozenset[str],
                 policy_sha256: str, expires_utc: datetime,
                 revocation_checked_utc: datetime, revocation_fresh_until_utc: datetime):
        if _issuer is not _POLICY_ISSUER:
            raise PermissionError("unapproved policy constructor")
        for name, value in locals().copy().items():
            if name not in ("self", "_issuer", "__class__"):
                object.__setattr__(self, name, value)


def _digest(value: object, label: str) -> str:
    if not isinstance(value, str) or _HEX.fullmatch(value) is None:
        raise ValueError(f"invalid {label}")
    return value


def _pairs(items: list[tuple[str, object]]) -> dict[str, object]:
    result = {}
    for key, value in items:
        if key in result:
            raise ValueError(f"duplicate manifest key: {key}")
        result[key] = value
    return result


def _fields(obj: object, required: set[str], label: str) -> dict:
    if not isinstance(obj, dict) or set(obj) != required:
        raise ValueError(f"invalid {label} fields")
    return obj


def _component(obj: object, name: str | None = None) -> Component:
    data = _fields(obj, {"name", "bytes", "sha256"}, "component")
    filename = data["name"]
    if not isinstance(filename, str) or not filename or len(filename) > 128:
        raise ValueError("invalid component name")
    if filename in (".", "..") or "/" in filename or "\\" in filename or ":" in filename:
        raise ValueError("component path escape")
    if name is not None and filename != name:
        raise ValueError("unexpected fixed component name")
    size = data["bytes"]
    if type(size) is not int or size <= 0 or size > 1 << 50:
        raise ValueError("invalid component size")
    return Component(filename, size, _digest(data["sha256"], "component sha256"))


def _utc_datetime(value: object, name: str) -> datetime:
    if not isinstance(value, str) or not value.endswith("Z"):
        raise ValueError(f"{name} must be UTC")
    try:
        dt = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise ValueError(f"invalid {name}") from exc
    return dt.astimezone(timezone.utc)


def _clock(value: datetime) -> datetime:
    if not isinstance(value, datetime) or value.tzinfo is None or value.utcoffset() is None:
        raise ValueError("timezone-aware clock required")
    return value.astimezone(timezone.utc)


def _load_json(raw: bytes, limit: int, label: str) -> dict:
    if type(raw) is not bytes or not (1 <= len(raw) <= limit):
        raise ValueError(f"invalid {label} bytes")
    try:
        return json.loads(raw.decode("utf-8"), object_pairs_hook=_pairs,
                          parse_constant=lambda x: (_ for _ in ()).throw(ValueError("invalid constant")))
    except (UnicodeError, json.JSONDecodeError) as exc:
        raise ValueError(f"invalid {label} JSON") from exc


def _digest_collection(value: object, label: str) -> frozenset[str]:
    if not isinstance(value, list) or len(value) > 1024:
        raise ValueError(f"invalid {label}")
    items = [_digest(x, label) for x in value]
    if len(set(items)) != len(items):
        raise ValueError(f"duplicate {label}")
    return frozenset(items)


def load_trusted_policy(policy_bytes: bytes, *, trusted_policy_sha256: str,
                        expected_source_commit: str, now_utc: datetime) -> TrustedReleasePolicy:
    """Load a policy anchored by the trusted host, not by the untrusted file.

    Mandatory fresh revocation state is part of the pinned policy. Updating
    revocations requires a newly approved policy digest from the trusted host.
    No signature verification or persistent secure clock is claimed here.
    """
    now = _clock(now_utc)
    anchor = _digest(trusted_policy_sha256, "trusted policy SHA256")
    if _COMMIT.fullmatch(expected_source_commit) is None:
        raise ValueError("invalid trusted source commit")
    policy = _load_json(policy_bytes, _MAX_POLICY_BYTES, "policy")
    actual = hashlib.sha256(policy_bytes).hexdigest()
    if not hmac.compare_digest(anchor, actual):
        raise ValueError("unapproved policy")
    fields = _fields(policy, {"schema", "source_commit", "approved_manifests",
                               "revoked_manifests", "expires_utc",
                               "revocation_checked_utc", "revocation_fresh_until_utc"}, "policy")
    if type(fields["schema"]) is not int or fields["schema"] != 1:
        raise ValueError("unsupported policy schema")
    if fields["source_commit"] != expected_source_commit:
        raise ValueError("policy source commit mismatch")
    allowed = _digest_collection(fields["approved_manifests"], "approved manifests")
    revoked = _digest_collection(fields["revoked_manifests"], "revoked manifests")
    if not allowed or allowed.intersection(revoked):
        raise ValueError("empty or revoked approval")
    expires = _utc_datetime(fields["expires_utc"], "policy expiration")
    checked = _utc_datetime(fields["revocation_checked_utc"], "revocation check")
    fresh_until = _utc_datetime(fields["revocation_fresh_until_utc"], "revocation freshness")
    if expires <= now or checked > now or fresh_until <= now:
        raise ValueError("expired policy or stale revocation")
    if fresh_until <= checked or (fresh_until - checked).total_seconds() > _MAX_REVOCATION_AGE_SECONDS:
        raise ValueError("invalid revocation freshness window")
    return TrustedReleasePolicy(_issuer=_POLICY_ISSUER, source_commit=expected_source_commit,
                                approved_manifests=allowed, revoked_manifests=revoked,
                                policy_sha256=actual, expires_utc=expires,
                                revocation_checked_utc=checked, revocation_fresh_until_utc=fresh_until)


def load_approved_release(manifest_bytes: bytes, *, policy: TrustedReleasePolicy,
                          sbom_bytes: bytes, now_utc: datetime) -> VerifiedRelease:
    """Verify manifest and SBOM with independently anchored, fresh policy.

    Pure metadata preflight, not a Windows OS authorization or launch permit.
    """
    now = _clock(now_utc)
    if not isinstance(policy, TrustedReleasePolicy):
        raise TypeError("trusted policy required")
    if now >= policy.expires_utc or now >= policy.revocation_fresh_until_utc or now < policy.revocation_checked_utc:
        raise ValueError("policy expired or revocation stale")
    if not isinstance(manifest_bytes, bytes) or not (1 <= len(manifest_bytes) <= _MAX_MANIFEST_BYTES):
        raise ValueError("invalid manifest bytes")
    actual = hashlib.sha256(manifest_bytes).hexdigest()
    if actual in policy.revoked_manifests:
        raise ValueError("revoked manifest")
    if actual not in policy.approved_manifests:
        raise ValueError("unapproved manifest")
    if type(sbom_bytes) is not bytes or not (1 <= len(sbom_bytes) <= _MAX_SBOM_BYTES):
        raise ValueError("invalid SBOM artifact")
    manifest = _load_json(manifest_bytes, _MAX_MANIFEST_BYTES, "manifest")
    data = _fields(manifest, {"schema", "release_id", "source_commit", "build_id",
                               "worker", "model", "dlls", "sbom_sha256", "expires_utc"}, "manifest")
    if type(data["schema"]) is not int or data["schema"] != 1:
        raise ValueError("unsupported manifest schema")
    for name in ("release_id", "build_id"):
        value = data[name]
        if not isinstance(value, str) or _ID.fullmatch(value) is None:
            raise ValueError(f"invalid {name}")
    if data["source_commit"] != policy.source_commit:
        raise ValueError("source commit mismatch")
    if not isinstance(data["expires_utc"], str) or not data["expires_utc"].endswith("Z"):
        raise ValueError("expiration must be UTC")
    try:
        expires = datetime.fromisoformat(data["expires_utc"].replace("Z", "+00:00"))
    except ValueError as e:
        raise ValueError("invalid expiration") from e
    if expires <= now:
        raise ValueError("manifest expired")
    worker = _component(data["worker"], "drm-llama-worker.exe")
    model = _component(data["model"], "model.gguf")
    if not isinstance(data["dlls"], list) or len(data["dlls"]) > 64:
        raise ValueError("invalid DLL inventory")
    dlls = tuple(_component(x) for x in data["dlls"])
    seen = {worker.name.casefold(), model.name.casefold()}
    for dll in dlls:
        if _DLL.fullmatch(dll.name) is None or dll.name.casefold() in seen:
            raise ValueError("invalid or duplicate DLL")
        seen.add(dll.name.casefold())
    sbom_sha = _digest(data["sbom_sha256"], "SBOM sha256")
    if not hmac.compare_digest(hashlib.sha256(sbom_bytes).hexdigest(), sbom_sha):
        raise ValueError("SBOM artifact digest mismatch")
    return VerifiedRelease(
        _issuer=_RELEASE_ISSUER, release_id=data["release_id"], source_commit=data["source_commit"],
        build_id=data["build_id"], worker=worker, model=model, dlls=dlls,
        sbom_sha256=sbom_sha, approved_manifest_sha256=actual,
        expires_utc=expires, policy_sha256=policy.policy_sha256,
    )
