"""Independent, bounded final acceptance of a full-route PR revision."""
import argparse
import json
import os
import time
import sys
from ci_evidence import REQUIRED_GATES, report
from collect_ci_evidence import collect, discover, discover_runs
from testing_report import stamp
from api_collection_metrics import Metrics, activate


def snapshot(repo, sha, token, discovery=discover, collector=collect):
    before = sorted(discovery(repo, sha, "pull_request", token))
    records = [collector(repo, *identity, token) for identity in before]
    after = sorted(discovery(repo, sha, "pull_request", token))
    if before != after:
        return None
    for identity, record in zip(before, records):
        run = record["run"]
        if (run["id"], run["run_attempt"]) != identity or run["head_sha"] != sha or run.get("event") != "pull_request":
            raise ValueError("unexpected run provenance")
    starts = [stamp(r["run"].get("created_at")) for r in records
              if r["run"]["workflow_id"] in REQUIRED_GATES and r["run"]["run_attempt"] == 1]
    cycle = {"sha": sha, "required_workflows": list(REQUIRED_GATES)}
    if starts and all(starts):
        cycle["started_at"] = min(starts).isoformat()
    result = report(records, cycle)
    result["collection"] = {"sha": sha, "event": "pull_request", "attempts": len(before),
                            "started_at": cycle.get("started_at"), "stable_discovery": True}
    return result


def accepted(result):
    return bool(result and result.get("route") == "full"
                and result.get("gates", {}).get("status") == "PASS"
                and result["gates"]["verified"] == len(REQUIRED_GATES)
                and result["cycle"]["status"] == "PASS"
                and result["cycle"]["seconds"] is not None)


def wait_for_final(repo, sha, token, timeout=3600, interval=30,
                   reader=snapshot, clock=time.monotonic, sleep=time.sleep):
    if timeout < 0 or interval <= 0:
        raise ValueError("invalid waiting limits")
    deadline = clock() + timeout
    while True:
        result = reader(repo, sha, token)
        if accepted(result):
            return result
        remaining = deadline - clock()
        if remaining <= 0:
            return result
        sleep(min(interval, remaining))


def latest_required(runs):
    """A hint only; never substitutes for the independent full snapshot."""
    latest = {}
    for run in runs:
        workflow = run["workflow_id"]
        if workflow in REQUIRED_GATES:
            previous = latest.get(workflow)
            if previous is None or (run["id"], run["run_attempt"]) > (
                    previous["id"], previous["run_attempt"]):
                latest[workflow] = run
    return latest


def readiness(runs):
    return sum(r.get("status") == "completed" and r.get("conclusion") == "success"
               for r in latest_required(runs).values())


def wait_two_phase(repo, sha, token, timeout=3600, interval=60,
                   listing=discover_runs, reader=snapshot,
                   clock=time.monotonic, sleep=time.sleep, discovery_grace=120):
    if timeout < 0 or interval <= 0 or discovery_grace < 0:
        raise ValueError("invalid waiting limits")
    started = clock()
    deadline = started + timeout
    while True:
        runs = listing(repo, sha, "pull_request", token)
        latest = latest_required(runs)
        ready = readiness(runs)
        missing = [name for w, name in REQUIRED_GATES.items() if w not in latest]
        failed = [REQUIRED_GATES[w] for w, r in latest.items()
                  if r.get('status') == 'completed' and r.get('conclusion') != 'success']
        print(f'Final: {ready}/{len(REQUIRED_GATES)} PASS; missing={missing}; failed={failed}', file=sys.stderr, flush=True)
        if failed or (missing and clock() - started >= discovery_grace):
            result = reader(repo, sha, token)
            if accepted(result):
                return result
            if result is None:
                result = {'status': 'PARTIAL', 'reason': 'unstable discovery'}
            result['early_exit'] = {'missing': missing, 'failed': failed}
            return result
        if ready == len(REQUIRED_GATES) or clock() >= deadline:
            result = reader(repo, sha, token)
            if accepted(result) or clock() >= deadline:
                return result
        remaining = deadline - clock()
        if remaining <= 0:
            return reader(repo, sha, token)
        # Cheap listing only while gates are pending; shorten the final tail.
        delay = interval / 4 if ready >= len(REQUIRED_GATES) - 1 else interval
        sleep(min(delay, remaining, max(0, discovery_grace - (clock() - started))) if missing and clock() - started < discovery_grace else min(delay, remaining))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo")
    parser.add_argument("sha")
    parser.add_argument("--timeout", type=int, default=3600)
    parser.add_argument("--interval", type=int, default=30)
    args = parser.parse_args()
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        parser.error("token required")
    metrics = Metrics()
    with activate(metrics):
        result = wait_two_phase(args.repo, args.sha, token, args.timeout, args.interval)
    output = result if result is not None else {"status": "PARTIAL", "reason": "unstable discovery"}
    output["api_collection_metrics"] = metrics.export()
    print(json.dumps(output, indent=2))
    return 0 if accepted(result) else 1


if __name__ == "__main__":
    raise SystemExit(main())
