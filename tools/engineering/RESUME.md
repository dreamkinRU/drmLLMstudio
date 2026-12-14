# Agent restart protocol

Entry point: issue #150. Implementation: PR #151.
State: branch engineering/agent-checkpoint-150, file agent-checkpoint.json.
Never merge the state branch into main.

1. Read the checkpoint and its blob SHA from GitHub.
2. Fetch the actual task PR, current head, base and exact-head CI.
3. If pending is non-null, inspect remote evidence before any new mutation.
   Never assume a timeout means failure. If evidence is insufficient, stop
   mutations on that task and record the blocker in issue #150.
4. Before a mutation, persist a unique operation identifier using the current
   blob SHA. On HTTP 409, reread and reconcile; never overwrite blindly.
5. Verify the mutation independently, then confirm with the current blob SHA.
6. If CI is pending, work only on a demonstrably independent task; do not
   weaken gates or merge a failing candidate.
7. Record next action and evidence in issue #150 before ending the cycle.

The active document is journal version 2: checkpoint, intent and evidence. Read checkpoint.revision and checkpoint.pending; never write the legacy flat schema.
Operation IDs alone are not sufficient evidence of arbitrary side effects;
the issue must record intended target and verification criteria before mutation.
The scheduler must be independently verified. This protocol does not create
a scheduler or guarantee a new chat will run.

Acceptance evidence: GitHub rejected a stale blob SHA with HTTP 409 during
probe 150-cas-probe-1; checkpoint revision 2 confirmed at a84b061c77d82c6ead5cc81fb715e3c55deff5ae.
This was a sequential stale-write test, not a simultaneous race.

## Current recovery boundary

V2 migration verified at ce30e1a6ef74986b5294a14b56d0a2d103a4fb39. Scheduler lookup returned HTTP 404 Action not found; do not infer task deletion or create duplicate schedules. Manual recovery remains available. Independent scheduled execution is not yet verified.

## Live acceptance (2026-12-10)

- Isolated state and target branches: engineering/resume-probe-150-state and engineering/resume-probe-150-target.
- Target commit: a55ba4d4bb2858d9f48fa22f7e1a547ea2d64a5a.
- Independently observed journal revision 2, one completed operation, no pending intent, one evidence record.
- Run 48582515607: Ubuntu and Windows both passed remote verification and read-only CLI replay.
- Temporary write-enabled workflow removed in 0043dd8961193d6e9b5884c2c0fb63259d28f597.
- Interruption was simulated by withholding confirmation. Simultaneous CAS and independent cloud-agent restart remain unverified. CLI recovery is not a cloud-agent scheduler.

## Atomic task completion (reservation snapshot v2)

The reservation snapshot starts at version 1 with tasks and claims. The first
CI-verified finish migrates it in one compare-and-swap write to version 2,
which adds a completed mapping keyed by task ID. Each entry contains an
immutable head_sha and owner. The same write removes the owner's active claim.
A matching replay is a no-op; mismatched SHA or owner, malformed evidence,
unowned tasks, and stale CAS tokens must fail closed.

Call resume_complete.complete with the exact branch HEAD and the required CI
runs for that HEAD. The old release helper does not record completion evidence
and must not be used by the CI completion path. After a network timeout,
reread the snapshot and reconcile by owner and SHA; never assume the write
failed or blindly overwrite. Completed entries are excluded from future claims.
