"""Run recovery once; never replay an uncertain external write."""
import argparse
import json
import os
from dataclasses import asdict
from resume_github import GitHubBackend
from resume_remote import RemoteEvidence
from resume_recovery import recover

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repository", required=True)
    parser.add_argument("--branch", required=True)
    parser.add_argument("--path", default="agent-checkpoint.json")
    args = parser.parse_args()
    backend = GitHubBackend(args.repository, args.branch, args.path,
                            os.environ.get("GITHUB_TOKEN"))
    decision = recover(backend, RemoteEvidence(backend, args.repository).verify)
    print(json.dumps(asdict(decision)))
    return 2 if decision.status == "BLOCKED" else 0

if __name__ == "__main__":
    raise SystemExit(main())
