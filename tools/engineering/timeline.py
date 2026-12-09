import argparse
import json
from pathlib import Path
from testing_report import duration

def timeline(report):
    origin=report.get("started_at")
    if not origin:
        raise ValueError("timeline origin missing")
    jobs=[]
    for job in report["jobs"]:
        steps=[]
        for step in job["steps"]:
            steps.append({"name":step["name"],"number":step["number"],
                "offset_seconds":duration(origin,step.get("started_at")),
                "seconds":step["seconds"],"conclusion":step["conclusion"]})
        jobs.append({"id":job["id"],"name":job["name"],
            "offset_seconds":duration(origin,job.get("started_at")),
            "seconds":job["seconds"],"steps":steps})
    return {"schema":1,"run_id":report["run_id"],"commit":report["commit"],
        "attempt":report["attempt"],"wall_seconds":report["wall_seconds"],"jobs":jobs}

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("report",type=Path)
    a=p.parse_args()
    print(json.dumps(timeline(json.loads(a.report.read_text(encoding="utf-8"))),indent=2))
