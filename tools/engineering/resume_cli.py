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
    parser.add_argument("--queue-path")
    parser.add_argument("--owner")
    args = parser.parse_args()
    if bool(args.queue_path) != bool(args.owner):
        parser.error("--queue-path and --owner must be supplied together")
    if args.queue_path == args.path:
        parser.error("journal and queue must be separate files")
    backend = GitHubBackend(args.repository, args.branch, args.path,
                            os.environ.get("GITHUB_TOKEN"))
    verify = RemoteEvidence(backend, args.repository).verify
    if args.queue_path:
        from resume_cycle import reservation_cycle
        from resume_dispatch import dispatch
        queue = GitHubBackend(args.repository, args.branch, args.queue_path,
                              os.environ.get("GITHUB_TOKEN"))
        decision = reservation_cycle(backend, verify, queue, set(), {})
        decision = dispatch(decision, queue, args.owner, set())
    else:
        decision = recover(backend, verify)
    print(json.dumps(asdict(decision)))
    return 2 if decision.status == "BLOCKED" else 0

if __name__ == "__main__":
    raise SystemExit(main())
