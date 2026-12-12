"""Independent GitHub API anchored cross-revision *observation*, never cache trust.

Checks previously published, completed workflow run/job/artifact metadata against
artifact ZIP bytes. Restores validated JSON *evidence* from a prior
revision into a fresh quarantine; NEVER restores compiled artifacts into Cargo
nor runs restored code. GitHub API checksums are not cryptographic source attestations.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
import zipfile

from compiled_cache_experiment import plan
from github_http_diagnostics import fail_closed_fetch

REPO = "dreamkinRU/drmLLMstudio"
BRANCH = "engineering/ci-regulation-automation"
WORKFLOW_ID = 450556716
SHA40 = re.compile(r"[0-9a-f]{40}\Z")
SHA64 = re.compile(r"[0-9a-f]{64}\Z")
# Historical independent producer and candidate workflow runs; never infer
# provenance from a JSON produced by the same runner alone.
CASES = (
    {"sha": "6c8abaaa4ada32ee8867f0518a1ad75cef08aa08",
     "run": 48909959535,
     "jobs": {"cpu": 150422487093, "vulkan": 150422486673},
     "artifacts": {"cpu": 16588638389, "vulkan": 16588916110}},
    {"sha": "a680bf3cc03ea4b29aef5a92c1edf3113bc1b9fa",
     "run": 48911086854,
     "jobs": {"cpu": 150426334377, "vulkan": 150426334807},
     "artifacts": {"cpu": 16588932510, "vulkan": 16588978553}},
)


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def hash_bytes(blob):
    return hashlib.sha256(blob).hexdigest()


def validate_run(run, case):
    require(isinstance(run, dict), "run is not JSON object")
    checks = {
        "id": case["run"], "workflow_id": WORKFLOW_ID,
        "head_sha": case["sha"], "head_branch": BRANCH,
        "event": "pull_request", "run_attempt": 1,
        "status": "completed", "conclusion": "success",
    }
    for key, value in checks.items():
        require(type(run.get(key)) is type(value) and run[key] == value,
                "independent run mismatch: " + key)
    require(run.get("repository", {}).get("full_name") == REPO,
            "repository mismatch")
    require(run.get("head_repository", {}).get("full_name") == REPO,
            "forked source not accepted")


def validate_job(jobs, case, mode):
    require(isinstance(jobs, list) and len(jobs) == 2, "incomplete producer job inventory")
    require(len({x.get("id") for x in jobs}) == 2, "duplicate producer jobs")
    require({x.get("name") for x in jobs} == {
        "Native cold/warm (cpu)", "Native cold/warm (vulkan)"},
        "wrong native producer job inventory")
    for job in jobs:
        expected_mode = "cpu" if job["name"].endswith("(cpu)") else "vulkan"
        require(job.get("id") == case["jobs"][expected_mode], "job ID mismatch")
        require(job.get("run_id") == case["run"], "job run mismatch")
        require(job.get("head_sha") == case["sha"], "job SHA mismatch")
        require(job.get("status") == "completed" and job.get("conclusion") == "success",
                "producer job not successful")
        require(job.get("workflow_name") == "Experimental native dependency cold-warm quarantine",
                "unexpected producer workflow")
    return next(x for x in jobs if x["id"] == case["jobs"][mode])


def validate_artifact_metadata(artifacts, case, mode):
    require(isinstance(artifacts, list) and len(artifacts) == 2,
            "incomplete provenance artifact inventory")
    matches = [a for a in artifacts if a.get("name") == "isolated-native-dependency-" + mode]
    require(len(matches) == 1, "missing or duplicate mode artifact")
    a = matches[0]
    require(a.get("id") == case["artifacts"][mode], "artifact ID mismatch")
    require(a.get("expired") is False, "expired producer artifact")
    require(type(a.get("size_in_bytes")) is int and 0 < a["size_in_bytes"] < 1024 * 1024,
            "unexpected artifact size")
    digest = a.get("digest")
    require(isinstance(digest, str) and digest.startswith("sha256:")
            and SHA64.fullmatch(digest[7:]), "missing independent GitHub artifact digest")
    binding = a.get("workflow_run") or {}
    require(binding.get("id") == case["run"], "artifact run binding mismatch")
    require(binding.get("head_sha") == case["sha"], "artifact source SHA mismatch")
    require(binding.get("head_branch") == BRANCH, "artifact branch mismatch")
    require(binding.get("repository_id") == binding.get("head_repository_id")
            and type(binding.get("repository_id")) is int,
            "cross-repository artifact prohibited")
    return a


def decode_evidence(archive, metadata, case, mode):
    require(isinstance(archive, bytes) and 0 < len(archive) <= 1024 * 1024,
            "ZIP is missing or oversized")
    require(len(archive) == metadata["size_in_bytes"], "artifact size mismatch")
    require(hash_bytes(archive) == metadata["digest"][7:], "GitHub artifact ZIP SHA256 mismatch")
    with zipfile.ZipFile(io.BytesIO(archive)) as bundle:
        infos = bundle.infolist()
        require(len(infos) == 1 and infos[0].filename == "native-dependency-" + mode + ".json",
                "unexpected evidence ZIP entries")
        info = infos[0]
        require(info.file_size <= 100_000 and not info.is_dir(), "oversized evidence entry")
        kind = (info.external_attr >> 16) & 0o170000
        require(kind in (0, 0o100000), "nonregular evidence entry")
        obj = json.loads(bundle.read(info))
    require(isinstance(obj, dict) and obj.get("schema") == 1
            and obj.get("status") == "SAME_SHA_QUARANTINE_ONLY", "invalid evidence schema")
    for key, value in (("source_sha", case["sha"]), ("mode", mode),
                       ("run_id", str(case["run"])), ("run_attempt", "1")):
        require(obj.get(key) == value, "independent evidence binding mismatch: " + key)
    ident = obj.get("identity") or {}
    require(ident.get("schema") == 1 and ident.get("mode") == mode
            and ident.get("source_sha") == case["sha"]
            and ident.get("cache_authorized") is False,
            "identity source or policy mismatch")
    require(isinstance(ident.get("compatibility_sha256"), str)
            and SHA64.fullmatch(ident["compatibility_sha256"]), "compatibility digest invalid")
    require(isinstance(obj.get("build_rs_sha256"), str)
            and SHA64.fullmatch(obj["build_rs_sha256"]), "build.rs digest invalid")
    require(obj.get("production_cache_authorized") is False
            and obj.get("cross_revision_reuse_proven") is False,
            "forbidden cache approval claim")
    q = obj.get("quarantine") or {}
    require(q.get("integrity_checked") is True
            and q.get("same_run_provenance_checked") is True
            and q.get("quarantine_only") is True
            and q.get("provenance_trusted") is False
            and q.get("execution_authorized") is False
            and q.get("restore_authorized") is False
            and q.get("production_restore_authorized") is False,
            "quarantine provenance flags invalid")
    require(type(q.get("verified_files")) is int and q["verified_files"] > 0,
            "native archive file inventory missing")
    require((obj.get("differential") or {}).get("status") == "SAME_SHA_DIFFERENTIAL_PASS",
            "same-revision differential missing")
    require((obj.get("differential") or {}).get("cache_authorized") is False,
            "differential may not grant cache authorization")
    cold, warm = obj.get("cold") or {}, obj.get("warm") or {}
    if mode == "cpu":
        require(cold.get("test_counts") == warm.get("test_counts")
                and isinstance(cold.get("test_counts"), list)
                and max(cold["test_counts"], default=0) >= 2,
                "CPU test differential mismatch")
    else:
        dig = cold.get("binary_sha256")
        require(isinstance(dig, str) and SHA64.fullmatch(dig)
                and warm.get("binary_sha256") == dig
                and cold.get("gpu_executed") is False
                and warm.get("gpu_executed") is False,
                "Vulkan link differential mismatch")
    return obj


def compare_revisions(producer, candidate, mode):
    status = plan(producer["identity"], candidate["identity"])
    require(status["status"] == "COMPATIBLE_INPUTS_ONLY", "ABI input digest mismatch")
    require(producer["build_rs_sha256"] == candidate["build_rs_sha256"],
            "build script not identical")
    if mode == "vulkan":
        binary_equal = producer["cold"]["binary_sha256"] == candidate["cold"]["binary_sha256"]
        binary_status = "SAME_HASH_NOT_ABI_PROOF" if binary_equal else "DIFFERENT_LINKED_BYTES"
    else:
        binary_status = "NO_CROSS_REVISION_BINARY_DIGEST_IN_EVIDENCE"
    return {"schema": 1, "status": "API_BOUND_COMPATIBLE_INPUTS_ONLY",
            "mode": mode, "source_sha": producer["source_sha"],
            "candidate_sha": candidate["source_sha"],
            "compatibility_sha256": producer["identity"]["compatibility_sha256"],
            "binary_observation": binary_status,
            "independent_github_api_metadata_checked": True,
            "source_compiler_attestation_signature_verified": False,
            "full_abi_equivalence_verified": False,
            "compiled_bytes_transferred": False,
            "compiled_bytes_restored": False,
            "compiled_bytes_executed": False,
            "production_cache_authorized": False,
            "cross_revision_compiled_restore_authorized": False,
            "tests_must_run": True}


def quarantined_evidence_restore(archive, mode, destination):
    """Restore only a validated JSON evidence file, never native libraries."""
    destination = Path(destination)
    require(not destination.exists() and not destination.is_symlink(), "non-fresh quarantine")
    require("target" not in destination.parts and "release" not in destination.parts,
            "Cargo destination not allowed")
    require(destination.parent.is_dir() and not destination.parent.is_symlink(),
            "quarantine parent invalid")
    with zipfile.ZipFile(io.BytesIO(archive)) as z:
        info = z.infolist()
        require(len(info) == 1 and info[0].filename == "native-dependency-" + mode + ".json",
                "only JSON evidence can be quarantined")
        require(info[0].file_size <= 100_000, "quarantine evidence size exceeded")
        payload = z.read(info[0])
        json.loads(payload)  # parsing only; no code execution
    destination.mkdir()
    output = destination / ("source-" + mode + ".json")
    output.write_bytes(payload)
    require(hash_bytes(output.read_bytes()) == hash_bytes(payload), "quarantine copy mismatch")
    return {"evidence_restored_to_quarantine": True,
            "evidence_sha256": hash_bytes(payload),
            "compiled_bytes_restored": False, "execution_authorized": False}


class StopRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None  # avoid forwarding GitHub token to signed blob host


def get_json(path, token):
    require(path.startswith("/repos/" + REPO + "/actions/"), "unsupported API endpoint")
    request = urllib.request.Request("https://api.github.com" + path, headers={
        "Authorization": "Bearer " + token,
        "Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "drm-native-quarantine-observer"})
    with fail_closed_fetch(request, urllib.request.urlopen, 30) as resp:
        payload = resp.read(2_000_001)
    require(len(payload) <= 2_000_000, "GitHub JSON response too large")
    return json.loads(payload)


def download_zip(artifact_id, token):
    url = "https://api.github.com/repos/" + REPO + "/actions/artifacts/" + str(artifact_id) + "/zip"
    req = urllib.request.Request(url, headers={
        "Authorization": "Bearer " + token, "Accept": "application/vnd.github+json",
        "User-Agent": "drm-native-quarantine-observer"})
    opener = urllib.request.build_opener(StopRedirect())
    try:
        fail_closed_fetch(req, opener.open, 30)
        raise ValueError("GitHub artifact endpoint did not redirect")
    except urllib.error.HTTPError as error:
        require(error.code in (301, 302, 303, 307, 308), "GitHub artifact download failed")
        signed = error.headers.get("Location", "")
    u = urllib.parse.urlsplit(signed)
    require(u.scheme == "https" and u.hostname and not u.username and not u.password,
            "unsafe signed artifact location")
    # Never carry Authorization onto a redirect host. GH supplies short-lived URL.
    with fail_closed_fetch(urllib.request.Request(signed, headers={
            "User-Agent": "drm-native-quarantine-observer"}), urllib.request.urlopen, 45) as resp:
        payload = resp.read(1_048_577)
    require(0 < len(payload) <= 1_048_576, "artifact exceeds JSON-only limit")
    return payload


def collect_case(case, token):
    r = get_json("/repos/" + REPO + "/actions/runs/" + str(case["run"]), token)
    j = get_json("/repos/" + REPO + "/actions/runs/" + str(case["run"]) + "/jobs?per_page=100", token)
    a = get_json("/repos/" + REPO + "/actions/runs/" + str(case["run"]) + "/artifacts?per_page=100", token)
    validate_run(r, case)
    require(j.get("total_count") == 2 and a.get("total_count") == 2,
            "GitHub inventory truncated or incomplete")
    result = {}
    for mode in ("cpu", "vulkan"):
        validate_job(j["jobs"], case, mode)
        meta = validate_artifact_metadata(a["artifacts"], case, mode)
        archive = download_zip(meta["id"], token)
        evidence = decode_evidence(archive, meta, case, mode)
        result[mode] = {"evidence": evidence, "zip": archive,
                        "artifact_sha256": hash_bytes(archive),
                        "artifact_id": meta["id"], "job_id": case["jobs"][mode]}
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)
    require(os.environ.get("GITHUB_REPOSITORY") == REPO,
            "repository context not accepted")
    token = os.environ.get("GH_TOKEN")
    require(token is not None and len(token) > 10, "read-only GH_TOKEN missing")
    prev, cand = [collect_case(c, token) for c in CASES]
    from tempfile import TemporaryDirectory
    observations = []
    with TemporaryDirectory(prefix="crossrev-quarantine-") as temp:
        for mode in ("cpu", "vulkan"):
            evidence = quarantined_evidence_restore(
                prev[mode]["zip"], mode, Path(temp) / ("source-" + mode))
            verdict = compare_revisions(prev[mode]["evidence"], cand[mode]["evidence"], mode)
            observations.append({**verdict, "source_run_id": CASES[0]["run"],
                "candidate_run_id": CASES[1]["run"],
                "source_job_id": prev[mode]["job_id"],
                "candidate_job_id": cand[mode]["job_id"],
                "source_artifact_id": prev[mode]["artifact_id"],
                "candidate_artifact_id": cand[mode]["artifact_id"],
                "source_artifact_sha256": prev[mode]["artifact_sha256"],
                "candidate_artifact_sha256": cand[mode]["artifact_sha256"],
                "quarantine": evidence})
    doc = {"schema": 1, "status": "INDEPENDENT_API_OBSERVATION_NO_NATIVE_RESTORE",
           "source_run": CASES[0]["run"], "candidate_run": CASES[1]["run"],
           "source_sha": CASES[0]["sha"], "candidate_sha": CASES[1]["sha"],
           "observations": observations,
           "github_api_not_cryptographic_attestation": True,
           "production_cache_authorized": False,
           "cross_revision_compiled_restore_authorized": False}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"status": doc["status"], "modes": [x["mode"] for x in observations],
                      "binary_observation": {x["mode"]: x["binary_observation"] for x in observations},
                      "production_cache_authorized": False}), flush=True)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError,
            zipfile.BadZipFile, urllib.error.URLError) as exc:
        print("FAIL CLOSED: " + str(exc), file=sys.stderr)
        sys.exit(1)
