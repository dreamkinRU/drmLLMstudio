# Agent claims and handoff

Parent: #48. Task: #50. Owner handles P0–P2; agents handle P3–P5. Existing repository gates remain mandatory.

## Claim
Read the current issue, dependencies, active scopes and open PRs. Only READY tasks with explicit write paths and a recorded base SHA are eligible. Until a create-only ref operation is verified, use explicit owner assignment to a distinct agent identity. Shared account identity is not proof of independent review. Do not overwrite or reset another agent's branch.

For automated claims, use a deterministic `work/issue-N` ref with a server-side create-only operation. A preflight GET followed by an upsert is not atomic. Exactly one successful creator may proceed; conflicts, ambiguous responses and timeouts require reconciliation, not retries that overwrite. A branch is a per-task lock, not a cross-task scope lock. Publish only disjoint READY scopes until a transactional scope allocator exists.

Record issue, agent ID, base SHA, branch, exact write paths and heartbeat. Use separate worktrees and writable build directories. Read access may be broader. Shared contracts, migrations, lockfiles and CI gates require exclusive coordination. Stop if scope must expand; request a separate task.

## Handoff
A stale heartbeat is not permission to steal a task. Inspect branch, commits, PR and CI; obtain explicit release or owner reassignment. Record successor, retained commits and new base if applicable. Never force-push to take over. If a claim response is lost, reconcile the ref and identity before writing.

## Race and failure cases
| Case | Expected response |
|---|---|
| Two agents claim one issue | One create-only winner; loser stops |
| Two issues overlap write paths | Do not publish both as READY; block second |
| Claim times out | Reconcile; no writes until ownership known |
| Agent disappears | Owner-approved handoff; preserve work |
| Scope expands | Stop and split or reauthorize |
| CI fails | Return to author; no merge |
| Same account reviews own work | Not independent evidence |

## Completion
Link PR, actual checks and scope diff. Owner reviews and authorizes merge under existing gates. Verify main before DONE. This document describes the protocol, not an implemented lock or enforcement system.
