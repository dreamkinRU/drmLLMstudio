# SEC-01 — sandboxrs compatibility and source audit
[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). PARTIAL / NOT ACCEPTED. Source reviewed at [81e14e5567fab1b88236e0b89c6741e8aa5f8f58](https://github.com/TarunKurella/sandboxrs-windows/tree/81e14e5567fab1b88236e0b89c6741e8aa5f8f58), version 0.1.1. Core minimum toolchain remains 1.85.0; separate compile-only compatibility workspace uses 1.90.0. This is a build experiment, not a runtime service or a decision to upgrade the whole application.

## Observed source findings
| ID | Source | Observed behavior | Disposition |
|---|---|---|---|
| ISO-A01 | [compile.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/compile.rs) | baseline recursively grants SystemRoot, ProgramFiles and CommonProgramFiles | candidate correction removes broad baseline ACL mutations; compatibility may fail |
| ISO-A02 | same | nested grant errors discarded even in explicit user roots | candidate correction propagates errors; reject detected reparse points; does not eliminate races or restore earlier grants |
| ISO-A03 | [child.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/child.rs) | terminate_tree discards Job::terminate error then returns Ok | candidate correction returns actual result |
| ISO-A04 | [job.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/job.rs) | max_memory is a per-process limit, not aggregate tree | candidate correction uses JobMemoryLimit/JOB_OBJECT_LIMIT_JOB_MEMORY |
| ISO-A05 | [probe.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/probe.rs) | helper selected from environment or self-copy; default branch does not run separate outside-write probe | runtime blocked until probe uses verified fixed artifact, bounded execution, valid positive/negative controls |
| ISO-A06 | [spawn.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/spawn.rs) | suspended launch and Job assignment exist; no independent pre-resume token/job policy proof established | runtime blocked |
| ISO-A07 | child.rs / appcontainer/mod.rs | root try_wait is not tree exit; Drop best-effort profile deletion is not an ACL rollback journal | runtime blocked until actual tree cleanup and owned ACL revocation verified |

These findings concern source behavior and missing guarantees, not demonstrated sandbox escapes. Four proposed source corrections are applied only in a clean pinned checkout by [prepare_upstream.py](../../tools/sandbox-compat/prepare_upstream.py); the upstream repository is not changed. CI compiles the patched candidate and narrow API signatures without invoking Sandbox::builder().build(), probe, spawn or native model. Build scripts of pinned dependencies still run on disposable hosted CI; this is not full supply-chain acceptance. Patch does not make upstream production safe. No native sandbox execution or ACL changes requested.

## Supervisor integration
WorkerSupervisor now accepts an owned-process adapter with an explicit scope-exit contract. Direct Child remains the trusted fixture path only. Termination request cannot release a resource reservation before observed scope exit. Three synthetic tests cover termination request, kill failure and poll failure. No implementation claiming SandboxChild root status equals Job exit is added. Normal explicit shutdown required; unresolved destruction still not proven safe.

## Next native evidence
Need fixed verified probe helper, safe dedicated test directories, pre-resume effective token/profile/Job/handle verification, transactional ACL grant/rollback, bounded job exit proof, actual read-only/RW/denied canary controls, network/handle and GPU tests. Test on disposable Windows first and separately on owner standard-user machine. No plain process fallback. REF-BASE/LLM-02/04/05 remain blocked for actual model execution. 
