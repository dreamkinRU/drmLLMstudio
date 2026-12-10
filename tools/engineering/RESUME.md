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
