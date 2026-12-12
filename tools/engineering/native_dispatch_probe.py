"""Fail-closed provenance check for branch-only native experiment dispatches."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess

REPOSITORY = "dreamkinRU/drmLLMstudio"
BRANCH = "refs/heads/engineering/ci-regulation-automation"
WORKFLOW_REF = REPOSITORY + "/.github/workflows/engineering-ab-cache.yml@" + BRANCH
EXPERIMENTS = frozenset(("probe", "cold-warm", "abi", "ab-cache"))
SHA_RE = re.compile(r"[0-9a-f]{40}\Z")


def verify(context, checkout_sha):
    candidate = context.get("CANDIDATE_SHA", "")
    if not SHA_RE.fullmatch(candidate):
        raise ValueError("candidate SHA must be exact lowercase 40-hex")
    required = {
        "GITHUB_EVENT_NAME": "workflow_dispatch",
        "GITHUB_REPOSITORY": REPOSITORY,
        "GITHUB_REF": BRANCH,
        "GITHUB_WORKFLOW_REF": WORKFLOW_REF,
        "GITHUB_SHA": candidate,
        "GITHUB_WORKFLOW_SHA": candidate,
    }
    for key, expected in required.items():
        if context.get(key) != expected:
            raise ValueError("dispatch origin mismatch: " + key)
    if checkout_sha != candidate:
        raise ValueError("checked-out source SHA mismatch")
    experiment = context.get("EXPERIMENT", "")
    if experiment not in EXPERIMENTS:
        raise ValueError("unsupported experiment")
    if context.get("GGML_CCACHE", "OFF") != "OFF":
        raise ValueError("compiled cache forbidden")
    return {
        "schema": 1,
        "status": "PASS",
        "event": "workflow_dispatch",
        "candidate_sha": candidate,
        "checkout_sha": checkout_sha,
        "workflow_sha": context["GITHUB_WORKFLOW_SHA"],
        "workflow_ref": context["GITHUB_WORKFLOW_REF"],
        "source_ref": BRANCH,
        "repository": REPOSITORY,
        "experiment": experiment,
        "run_id": context.get("GITHUB_RUN_ID"),
        "run_attempt": context.get("GITHUB_RUN_ATTEMPT"),
        "native_execution_authorized": experiment != "probe",
        "production_cache_authorized": False,
        "abi_equivalence_verified": False,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    checkout_sha = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True
    ).strip()
    report = verify(os.environ, checkout_sha)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("Verified exact branch workflow + source identity; experiment:", report["experiment"])


if __name__ == "__main__":
    main()
