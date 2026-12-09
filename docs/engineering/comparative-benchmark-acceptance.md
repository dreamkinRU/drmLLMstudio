# Comparative benchmark acceptance matrix

Status: proposed measurement procedure for #80; no measurements performed.
Execution requires integrated P2, an authorized runner and MASTER approval of the
actual comparison commit, workloads and resource budget.

## Matrix

| OS | Cache state | Scheduling | Minimum independent observations |
|---|---|---|---:|
| Windows | Cold | Serial / parallel | 20 each |
| Windows | Warm | Serial / parallel | 20 each |
| Linux | Cold | Serial / parallel | 20 each |
| Linux | Warm | Serial / parallel | 20 each |

Each cell uses the same pinned commit, task plan, inputs, toolchain and total
resource budget within its OS. Serial means one worker; parallel means two
workers for two independent tasks. Record actual concurrency; do not compare
a single-task plan as evidence of parallel speedup. Compare within OS, not
across unlike hardware. Alternate serial/parallel order across paired blocks.
Record runner image, CPU, RAM, disk, versions, background load and cache policy.
Cold means documented reset of relevant caches before every observation;
warm means documented priming with identical inputs. Never delete shared caches.
If isolation prevents warm reuse, report that limitation rather than relabeling.

## Reproduction

Use a clean detached worktree at the approved integrated SHA. Keep all output,
plans and policies outside it. Python 3.10+ and Git are required; use Python
3.12 and Node 22 to match engineering smoke CI. Run from repository root.

    git rev-parse HEAD
    git status --porcelain
    python --version
    node --version
    python -m unittest discover -s tools/engineering -p "test_*.py"
    python tools/engineering/smoke_orchestrator.py

For the wall-clock baseline (not a parallel experiment):

    python tools/engineering/measure.py --output ../engineering-results --phase cold --runs 1 -- python tools/engineering/smoke_orchestrator.py
    python tools/engineering/measure.py --output ../engineering-results --phase warm --runs 20 -- python tools/engineering/smoke_orchestrator.py

Use a fresh external output root per observation, e.g. ../results/windows-cold-serial-001; never reuse an observation root. Replace the example --output paths with unique roots containing OS, cache state, mode and observation ID. For the warm 20-run baseline, retain the unique series root and each indexed log; for individually paired observations use --runs 1 and a fresh root each time. Repeat cold command after each documented reset. Warm observations must use
the same documented cache state; the phase flag alone is not proof.

For serial/parallel comparisons save this example as ../benchmark-plan.json:

    {"schema":1,"tasks":[{"id":"a","depends_on":[],"request":{"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":180}},{"id":"b","depends_on":[],"request":{"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":180}}]}

The example matches task_dag.layers and executor.validate: exact schema/tasks keys, unique ASCII IDs, empty dependency lists, approved web-gateway-tests task, integer runs=1 and timeout_seconds=180 within bounds. The executor labels its internal measurement warm; external reset evidence, not that label, determines the matrix cell.

Use a reviewed external resource policy JSON with memory_bytes, cpu_percent,
max_processes and timeout_seconds, identical for both modes. Linux requires
an authorized delegated cgroup parent; Windows uses its native controller.
Do not run an unbounded substitute and call it a bounded comparison.

    python tools/engineering/orchestrator.py ../benchmark-plan.json --output ../serial-results --workers 1 --resource-policy ../policy.json
    python tools/engineering/orchestrator.py ../benchmark-plan.json --output ../parallel-results --workers 2 --resource-policy ../policy.json

On Linux append --cgroup-parent with the actual authorized delegated path to
both commands. Replace ../serial-results and ../parallel-results with fresh per-observation roots as above. The orchestrator divides the plan-wide policy by worker count;
record effective per-worker limits. Repeat each command in its assigned
matrix cell. Confirm independent writable worktrees/build outputs and no
cross-task cache writes. The example is a gateway workload, not full product
acceptance; additional approved workloads need their own matrix.

## Evidence and acceptance

Retain every attempted run, including failed, cancelled, timed-out, skipped
and launch-error runs. Record run ID, attempt, commit, command/plan digest,
environment fingerprint, reset/prime evidence, timestamps, exit status,
summary.json, artifact-index.json, CAS digest and executor/resource logs.
For measure.py retain report.json and referenced logs. Verify artifact digests
and redact sensitive logs before publication.

Report wall-clock makespan, per-task execution time, queue delay separately
from execution, CPU time/utilization, peak process-tree RAM, cache hits/misses
and bytes, failure/timeout/cancellation counts and test counts. Use authorized
runner instrumentation for metrics not exposed by existing tools; mark
unavailable metrics NOT MEASURED, never zero. GitHub queue time is separate
from local scheduler queue time. Record sampling interval and units.

Report n attempted, n valid, p50 and nearest-rank p95 for comparable successful
observations, plus paired speedup and uncertainty (e.g. paired bootstrap 95%
interval with recorded seed and resample count). Do not pool incompatible
cells or silently discard failures. Incomplete/failed series are not accepted
as successful performance evidence; retain raw data and repeat after diagnosis.
No numeric speedup threshold is approved here. MASTER must approve thresholds
before execution; do not infer acceptance from a single faster run.

All mandatory tests and resource isolation checks must pass without weakening
gates. Verify identical workload/test coverage and no unexplained skips.
Report missing instrumentation as a blocker to the corresponding metric.
Independent review must verify raw evidence, provenance, scope and reproducibility.
Rollback: revert this documentation PR. No runtime or CI changes.
