"""Read-only cross-wave discovery. No claim, writes to remote or worker launch."""
import argparse
import json
import re
import subprocess
from pathlib import Path

def require(cond, msg):
    if not cond:
        raise ValueError(msg)

def git(*args):
    return subprocess.check_output(["git", *args], stderr=subprocess.PIPE, text=True, encoding="utf-8").strip()

def fetch_json(remote, ref, path):
    require(re.fullmatch(r"[a-zA-Z0-9._/-]+", ref) and ".." not in ref, "invalid ref")
    require(re.fullmatch(r"[a-zA-Z0-9._/-]+", path) and ".." not in path, "invalid path")
    git("fetch", "--quiet", "--no-tags", remote, "refs/heads/" + ref)
    sha = git("rev-parse", "FETCH_HEAD")
    return sha, json.loads(git("show", sha + ":" + path))

def discover(registry, loader, session=None, prefer_profile=None):
    require(registry.get("schema") == 1, "unsupported registry")
    sources = registry.get("sources", [])
    require(sources and len({s["id"] for s in sources}) == len(sources), "duplicate/empty sources")
    result = {"sources": [], "candidates": [], "owned": [], "errors": [], "references": []}
    for source in sorted(sources, key=lambda x: (x["priority"], x["id"])):
        if source["type"] != "cas":
            result["references"].append(source)
            continue
        try:
            manifest_sha, manifest = loader(source["manifest_ref"], source["manifest_path"])
            state_sha, state = loader(source["state_ref"], source["state_path"])
            require(manifest["wave"] == state["wave"] == source["wave"], "wave mismatch")
            require(manifest["base"] == source["base"], "base mismatch")
            cards = manifest["cards"]
            slots = state["slots"]
            require(len(cards) == len({c["id"] for c in cards}) and set(slots) == {c["id"] for c in cards}, "slot mismatch")
            owners = [s["session"] for s in slots.values() if s["session"]]
            require(len(owners) == len(set(owners)), "duplicate sessions")
            counts = {k: 0 for k in ("OPEN", "CLAIMED", "REVIEW", "BLOCKED", "DONE")}
            for card in cards:
                slot = slots[card["id"]]
                require(slot["status"] in counts, "invalid state")
                require((slot["status"] == "OPEN") == (not slot["session"]), "slot owner inconsistent")
                counts[slot["status"]] += 1
            require(source["stage"] in ("ACTIVE", "REVIEW_ONLY", "CLOSED"), "unknown source stage")
            result["sources"].append({"id": source["id"], "stage": source["stage"], "counts": counts, "manifest_sha": manifest_sha, "state_sha": state_sha})
            for card in cards:
                slot = slots[card["id"]]
                item = {"source": source["id"], "task": card["id"], "goal": card["goal"], "profile": card.get("profile"), "base": manifest["base"], "manifest_ref": source["manifest_ref"], "state_ref": source["state_ref"], "readme_path": source["readme_path"], "priority": source["priority"]}
                if session and slot["session"] == session and slot["status"] == "CLAIMED":
                    result["owned"].append(item)
                if source["stage"] == "ACTIVE" and slot["status"] == "OPEN":
                    # Profile preference is only ordering, never a filter.
                    result["candidates"].append(item)
        except (ValueError, KeyError, TypeError, subprocess.SubprocessError, OSError) as exc:
            result["errors"].append({"source": source["id"], "error": str(exc)})
    result["candidates"].sort(key=lambda c:(c["priority"], 0 if prefer_profile and c["profile"] == prefer_profile else 1))
    if result["owned"]:
        result["status"] = "RESUME_OWNED"
        result["candidates"] = []
    elif result["errors"]:
        result["status"] = "PARTIAL_UNKNOWN"
    elif result["candidates"]:
        result["status"] = "OPEN_FOUND"
    else:
        result["status"] = "NO_OPEN_IN_REGISTERED_CAS_SOURCES_CHECK_ISSUES_AND_RESERVE"
    return result

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--remote", default="origin")
    p.add_argument("--session")
    p.add_argument("--prefer-profile")
    args=p.parse_args()
    registry=json.loads(Path(__file__).with_name("REGISTRY.json").read_text(encoding="utf-8"))
    report=discover(registry, lambda ref,path:fetch_json(args.remote,ref,path), args.session, args.prefer_profile)
    print(json.dumps(report,ensure_ascii=False,indent=2))
    if report["errors"]:
        return 2
    return 0

if __name__=="__main__":
    raise SystemExit(main())
