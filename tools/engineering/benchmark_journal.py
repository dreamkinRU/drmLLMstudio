"""Compare durable journal write overhead using identical synthetic results."""
import json
import statistics
import tempfile
import time
from pathlib import Path
from execution_journal import append

def measure(root, count, unified):
    start=time.perf_counter()
    for i in range(count):
        result={"task":str(i),"result":{"status":"passed","exit_code":0}}
        evidence={"task":str(i),"files":{"request.json":"0"*64}}
        if unified:
            append(root/"transaction.jsonl",{**result,"files":evidence["files"]})
        else:
            append(root/"evidence.jsonl",evidence)
            append(root/"result.jsonl",result)
            append(root/"transaction.jsonl",{**result,"files":evidence["files"]})
    return time.perf_counter()-start

def measure_artifacts():
    from orchestrator import sync_artifacts
    from recovery_artifacts import manifest, verify
    samples={"hash_only":[],"hash_sync_verify":[]}
    for i in range(5):
        for durable in (bool(i%2),not bool(i%2)):
            with tempfile.TemporaryDirectory() as d:
                root=Path(d)/"task"
                root.mkdir()
                for j in range(20):
                    (root/str(j)).write_bytes(b"x"*65536)
                start=time.perf_counter()
                hashes=manifest(root)
                if durable:
                    sync_artifacts(root)
                    if not verify(root,hashes):
                        raise RuntimeError("benchmark artifact mismatch")
                samples["hash_sync_verify" if durable else "hash_only"].append(time.perf_counter()-start)
    return {"files":20,"bytes_per_file":65536,"samples_seconds":samples,
            "median_seconds":{k:statistics.median(v) for k,v in samples.items()}}

def main():
    samples={"triple":[],"unified":[]}
    for i in range(5):
        for unified in (bool(i%2),not bool(i%2)):
            with tempfile.TemporaryDirectory() as d:
                samples["unified" if unified else "triple"].append(measure(Path(d),100,unified))
    medians={k:statistics.median(v) for k,v in samples.items()}
    print(json.dumps({"tasks_per_sample":100,"samples_seconds":samples,"median_seconds":medians,"speedup":medians["triple"]/medians["unified"]},sort_keys=True))

    print(json.dumps({"artifact_sync":measure_artifacts()},sort_keys=True))

if __name__=="__main__":
    main()
