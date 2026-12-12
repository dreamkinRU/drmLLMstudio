# Stage 8 — dispatch-only Windows native experiments

## Change and scope

The optional experiments
`.github/workflows/engineering-native-dependency-experiment.yml` and
`.github/workflows/engineering-native-abi-manifest.yml` now have **only
`workflow_dispatch`**. Their `pull_request` triggers are removed. A manual
dispatch requires the full lowercase 40-hex `candidate_sha`; checkout is
pinned to that source SHA and validated, including the cheap ABI unit-test job.

**GitHub caveat:** the updated workflow definitions live in Draft PR #157,
not the default branch. The GitHub Actions `workflow_dispatch` API/UI may
require the workflow file on the default branch. The old default-branch
workflow definition is **not** proof that the new candidate-SHA input
contract is active. Only use a dispatch that demonstrably resolves the
updated workflow; do not merge or alter `main` to make it available without
separate authorization.

Production compiled cache remains **NOT APPROVED**. Both experiments still
enforce `GGML_CCACHE=OFF`, `GGML_NATIVE=OFF`, exact SHA and dependency
preflight. They transfer only JSON evidence; no compiled-cache restore.

The new `tools/engineering/test_native_experiment_scheduler.py` is run
as part of existing mandatory Engineering main smoke test discovery on
Windows and Linux. It fails if either costly workflow regains an automatic
`pull_request`, `push`, or `schedule` trigger, if mandatory nine gates
change, or if source/policy guards disappear. The existing required gates
in `tools/engineering/ci_evidence.py` are untouched: desktop, telemetry,
CI evidence, sandbox compatibility, main smoke, shared environment,
core, native CPU and Vulkan link. Final acceptance must continue to
collect 9/9 real PASS results.

## Observed previous cost — not yet a new-cycle measurement

Accepted HEAD `ab19d7953ee513a5ca446b58f892c52fbb27c39b`
had 16/16 workflows SUCCESS, mandatory 9/9 gates PASS, 21 jobs, total
3940 runner-seconds and 65 summed queue-seconds. Actual GitHub job
timestamps for the optional experimental runs:

| Optional experiment | Jobs | Runner-seconds |
|---|---:|---:|
| Native cold/warm, CPU + Vulkan | 2 | 270 + 497 = 767 |
| Native ABI, CPU + Vulkan | 2 | 305 + 545 = 850 |
| ABI unit regressions | 1 | 5 |
| **Total optional jobs removed from automatic PR trigger** | **5** | **1622** |

The 1622 seconds were 41.2% of observed total runner time at that
HEAD. They represent potentially avoided runner work, **not an
independently measured reduction** for the new revision. Validate
the new HEAD by checking that neither experimental workflow appears
among PR-triggered runs, all nine mandatory gates PASS, and then
recalculating runner-seconds from actual job timestamps.

The experimental test logic and standalone artifacts remain available
when a verified manual run is supported. Stage 7.1 ABI equivalence and
independent signed native builder remain unproven. Do not waive
TRUST-01, SEC-01, CHAT-06 or promote PR #157 from Draft.

## Stage 9 — branch-only reusable dispatch (candidate; no live dispatch yet)

The two costly native workflows remain **non-automatic**. Their only
triggers are now `workflow_dispatch` and `workflow_call`; the latter is
invoked only from the branch-local `engineering-ab-cache.yml` dispatcher.
Its existing file path is present on `main`, whereas the two native workflow
paths are not. This does **not** prove GitHub will honor the branch version
of the dispatcher: the old `main` copy has a different input contract.

The dispatcher requires a 40-hex `candidate_sha` and an explicit
`experiment` choice, defaulting to `probe`. The cheap Linux
`dispatch_probe` checks event, repository, branch, exact source SHA,
workflow reference and workflow SHA **before checkout**, repeats the validation
after a pinned, credential-free checkout, then emits JSON evidence.
All expensive jobs depend on its successful `authorized` output. The
reusable native jobs independently require `workflow_dispatch`, branch and
matching SHA; their existing cache prohibition and JSON-only evidence remain.
The `ab-cache` mode preserves the preexisting A/B benchmark only by explicit
selection; it is not part of mandatory CI.

**Fail closed until independent proof:** do not manually run the default
branch's older `engineering-ab-cache.yml`: it does not have the same guarded
contract and could start expensive jobs. Before approving a native run,
observe a *probe-only* execution on the intended PR ref and independently
verify its job steps, exact SHA, workflow identity, input selection and JSON
artifact. A successful unit test or workflow registration is not such proof.
The available ChatGPT GitHub connector cannot initiate workflow dispatch;
no live probe was run in this stage. If GitHub cannot execute the branch
definition, the operational path remains BLOCKED; do **not** alter `main`
or route to another privileged workflow. Never run experimental native jobs
through a PR event. No production compiled restore is authorized:
`GGML_CCACHE=OFF`, `production_cache_authorized=false`, and full ABI trust
remain unchanged. Gate count remains nine.

To revert this stage without affecting Stage 8, restore the previous
`engineering-ab-cache.yml` and remove `workflow_call` from the two
native experiment workflows, reverting the corresponding policy tests and
probe helper in a new reviewed PR commit. Nothing was changed in `main`.
