"""Read-only live acceptance of an already staged pending file operation."""
import argparse
import os
from resume_github import GitHubBackend
from resume_journal import Journal
from resume_remote import RemoteEvidence

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--repository", required=True)
    p.add_argument("--branch", required=True)
    args = p.parse_args()
    if not args.branch.startswith("engineering/resume-probe-"):
        p.error("dedicated probe branch required")
    backend = GitHubBackend(args.repository, args.branch, "agent-checkpoint.json",
                            os.environ.get("GITHUB_TOKEN"))
    raw, token = backend.read()
    journal = Journal.decode(raw)
    intent = journal.intent
    if intent is None:
        if not journal.evidence:
            raise RuntimeError("probe requires pending or confirmed evidence")
        intent = journal.evidence[-1].intent
    evidence = RemoteEvidence(backend, args.repository).verify(intent)
    if journal.intent is None and evidence != journal.evidence[-1]:
        raise RuntimeError("confirmed evidence differs from remote evidence")
    if evidence is None:
        raise RuntimeError("remote evidence not verified")
    if backend.read()[1] != token:
        raise RuntimeError("probe checkpoint changed")
    print(evidence.encode())

if __name__ == "__main__":
    main()
