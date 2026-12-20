"""One wave, one immutable manifest, one GitHub CAS file. Standard library only.

Ported from PR #212 for development-w1 (B073, card D1-33): task selection is
delegated to the independently approved D1-01 pure selector
dispatch_next.choose; profile is advisory, an existing own CLAIMED slot has
priority over any new OPEN, foreign CLAIMED slots are never touched. The
atomic CAS claim itself is unchanged.
"""
import argparse
import copy
import json
import os
import random
import re
import subprocess
import sys
import time
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engineering"))
from dispatch_next import choose

QUEUE = os.environ.get("DRMLEAD_QUEUE", "coordination/development-w1")
STATE = "tools/dispatch/state.json"
MANIFEST = "tools/dispatch/wave.json"
HEX = r"[a-f0-9]{40}"
SESSION = r"[a-z0-9][a-z0-9-]{11,47}"


def require(value, message):
    if not value:
        raise ValueError(message)


def validate(plan, state):
    wave = plan.get("wave")
    require(isinstance(wave, str) and wave and state.get("wave") == wave and re.fullmatch(HEX, plan["base"]), "wave/base")
    cards = plan["cards"]
    require(len(cards) == len(state["slots"]) and cards, "count")
    ids, paths, sessions = set(), set(), set()
    for c in cards:
        key = c["id"]
        require(re.fullmatch(r"D[123]-[0-9]{2}", key) and key not in ids, "id")
        ids.add(key)
        require(c["files"] and c["goal"] and c["tests"] and c["accept"], "incomplete card")
        for path in c["files"]:
            p = PurePosixPath(path)
            require(not p.is_absolute() and ".." not in p.parts and str(p) == path
                    and re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_./-]*", path), "path")
            path = path.casefold()
            require(all(path != x and not path.startswith(x + "/") and not x.startswith(path + "/")
                        for x in paths), "scope collision")
            paths.add(path)
        slot = state["slots"][key]
        require(set(slot) == {"status", "session", "commit", "report"}, "slot")
        status = slot["status"]
        require(status in ("OPEN","CLAIMED","REVIEW","BLOCKED","DONE"), "status")
        if status == "OPEN":
            require(slot == blank(), "open")
            continue
        owner = slot["session"]
        require(re.fullmatch(SESSION, owner) and owner not in sessions, "duplicate/invalid session")
        sessions.add(owner)
        if status in ("REVIEW","DONE"):
            require(re.fullmatch(HEX, slot["commit"]) and slot["commit"] != plan["base"], "commit")
        else:
            require(slot["commit"] == "", "unexpected commit")
        require(isinstance(slot["report"],str) and len(slot["report"]) <= 900, "report")
        require(bool(slot["report"].strip()) == (status != "CLAIMED"), "report required")
    require(set(state) == {"wave","slots"} and ids == state["slots"].keys(), "slot keys")


def blank():
    return dict(status="OPEN",session="",commit="",report="")


def select(plan, state, session, profile=None):
    """Pure selection on top of the approved D1-01 choose.

    An existing CLAIMED slot of this session wins over any new OPEN; a session
    holding a non-CLAIMED slot may not claim again; otherwise the profile is
    advisory and the first OPEN card in manifest order is eligible. No I/O,
    no mutation, foreign slots are never selected or modified.
    """
    chosen = choose(plan, state, session, profile or "*")
    if chosen is not None:
        return chosen
    if any(v["session"] == session for v in state["slots"].values()):
        return None
    open_ids = [c["id"] for c in plan["cards"] if state["slots"][c["id"]]["status"] == "OPEN"]
    if not open_ids:
        return None
    if profile:
        for card in plan["cards"]:
            if card.get("profile") == profile and card["id"] in open_ids:
                return card["id"]
    return open_ids[0]


def transition(plan, old, session, action, key=None, commit="", report="", direction=None, profile=None):
    validate(plan, old)
    require(re.fullmatch(SESSION, session), "use a fresh session id")
    new = copy.deepcopy(old)
    slots = new["slots"]
    held = next((k for k,v in slots.items() if v["session"] == session), None)
    if action == "claim":
        if held:
            require(key in (None,held), "one card per session")
            return held, new
        require(not direction or not key, "choose direction or task")
        key = key or select(plan, old, session, profile)
        require(key in slots and slots[key]["status"] == "OPEN", "occupied or full")
        slots[key].update(status="CLAIMED", session=session)
    else:
        require(action in ("review","blocked") and held and held == key, "wrong task")
        require(slots[key]["status"] == "CLAIMED", "not claimed")
        slots[key].update(status=action.upper(),commit=commit,report=report)
    validate(plan, new)
    return key, new


def check_diff(card, paths):
    require(bool(paths) and set(paths) == set(card["files"]), "empty or outside scope")


def git(*args, data=None):
    return subprocess.check_output(["git",*args],input=None if data is None else data.encode("utf-8")).decode("utf-8").strip()


def inspect_result(plan, card, sha):
    require(re.fullmatch(HEX, sha), "full result SHA")
    base = plan["base"]
    require(git("merge-base",base,sha) == base, "wrong base")
    require(git("rev-list","--count",base+".."+sha) == "1", "one commit required")
    require(git("show","-s","--format=%P",sha) == base, "must have single parent")
    files = git("diff","--no-renames","--name-only",base,sha).splitlines()
    check_diff(card,files)
    for path in files:
        require(git("ls-tree",sha,"--",path).startswith("100644 blob "), "regular files only")
    git("diff","--check",base,sha)
    return files


def read(head, path):
    return json.loads(git("show",head+":"+path))


def publish(remote, session, action, key=None, commit="", report="", direction=None, profile=None, plan=None):
    # Never update a worktree or force-push. Each contender commits to the
    # exact parent it read. Only a fast-forward may win. Retry on contention.
    ref = "refs/heads/" + QUEUE
    approved = plan or json.loads(Path(__file__).with_name("wave.json").read_text(encoding="utf-8"))
    for _ in range(20):
        git("fetch","--quiet","--no-tags",remote,ref)
        head = git("rev-parse","FETCH_HEAD")
        if git("ls-remote",remote,ref).split()[0] != head:
            continue
        plan, old = read(head,MANIFEST), read(head,STATE)
        require(plan == approved, "manifest changed")
        task, new = transition(plan,old,session,action,key,commit,report,direction,profile)
        card = next(c for c in plan["cards"] if c["id"] == task)
        branch = "work/"+plan["wave"]+"/"+task.lower()+"-"+session
        if new == old:
            return card, branch, new["slots"][task]
        if action == "review":
            require(git("ls-remote",remote,"refs/heads/"+branch).split()[:1] == [commit], "head mismatch")
            inspect_result(plan,card,commit)
        raw = json.dumps(new,ensure_ascii=False,indent=2)+"\n"
        blob = git("hash-object","-w","--stdin",data=raw)
        # Rebuild just the trees along the state path without touching the index.
        obj = "100644 blob " + blob
        parts = STATE.split("/")
        for i in reversed(range(len(parts))):
            target = head+":"+"/".join(parts[:i])
            entries = git("ls-tree",target).splitlines()
            entries = [obj+"\t"+parts[i] if e.split("\t",1)[1] == parts[i] else e for e in entries]
            tree = git("mktree",data="\n".join(entries)+"\n")
            obj = "040000 tree "+tree
        tip = git("commit-tree",tree,"-p",head,"-m",f"{plan['wave']} {action} {task} {session}")
        require(read(tip,STATE)==new and git("diff","--name-only",head,tip)==STATE,"bad transaction")
        res = subprocess.run(["git","push","--quiet",remote,tip+":"+ref],capture_output=True)
        git("fetch","--quiet","--no-tags",remote,ref)
        current = git("rev-parse","FETCH_HEAD")
        latest = read(current,STATE)
        validate(approved,latest)
        if latest["slots"][task] == new["slots"][task]:
            return card,branch,latest["slots"][task]
        require(res.returncode and current != head, "push failed or state changed")
        time.sleep(random.uniform(.1,.6))
    raise RuntimeError("contention: reread the queue")


if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("action",choices=["claim","review","blocked","verify","status"])
    p.add_argument("--profile")
    p.add_argument("--direction",choices=["D1","D2","D3"])
    p.add_argument("--session")
    p.add_argument("--task")
    p.add_argument("--commit",default="")
    p.add_argument("--report",default="")
    p.add_argument("--remote",default="origin")
    p.add_argument("--manifest",default=str(Path(__file__).with_name("wave.json")))
    args=p.parse_args()
    plan=json.loads(Path(args.manifest).read_text(encoding="utf-8"))
    if args.action=="status":
        git("fetch","--quiet",args.remote,"refs/heads/"+QUEUE)
        state=read("FETCH_HEAD",STATE)
        validate(plan,state)
        print(json.dumps(state,ensure_ascii=False,indent=2))
    elif args.action=="verify":
        card=next(c for c in plan["cards"] if c["id"]==args.task)
        print(inspect_result(plan,card,args.commit))
    else:
        if not args.session:
            p.error("--session required")
        print(json.dumps(publish(args.remote,args.session,args.action,args.task,args.commit,args.report,args.direction,args.profile,plan),
                         ensure_ascii=False,indent=2))
