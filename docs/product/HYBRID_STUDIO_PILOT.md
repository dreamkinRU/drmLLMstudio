# Hybrid Studio Pilot

**Status:** PILOT — Phase 1 is manual; Phase 2 is proposed and separately gated.

References: [product coordination](WORKFLOW.md) · [PM charter](PRODUCT_MANAGER.md) · [development regulation](../engineering/DEVELOPMENT_REGULATION.md) · [acceptance and evidence](../quality/ACCEPTANCE.md).

## Purpose

Run one owner-approved task through **Owner → PM → Developer → QA → Owner** with narrow permissions, observable acceptance criteria, and evidence linked to the exact reviewed SHA. The pilot does not replace the development regulation, product gates, or human accountability.

## Roles and boundaries

| Role | Accountable for | Must not do |
| --- | --- | --- |
| Product Owner | Product scope, priorities, acceptance, human review, merge and release decisions | Delegate a decision that remains explicitly reserved to the owner |
| PM | Task card, dependencies, assignments, acceptance criteria, escalation | Expand scope, self-certify critical work, merge, or infer permissions from documentation |
| Developer | Implementation inside approved paths, tests, commits, draft PR, evidence | Edit excluded files, disable gates, force-push or rewrite history, change rulesets, merge, release, or close unrelated items |
| QA | Independent review run, evidence audit, findings and retest | Present author review as human approval or mark an unrun check as `PASS` |
| Human reviewer | Product and engineering review after the latest commit | Approve a stale SHA or unresolved blocking finding |

A separate QA run is a process control, not independent human acceptance. If QA is unavailable, the affected task remains blocked instead of claiming independent review.

## Task lifecycle

1. Verify the actual base SHA, worktree state, open PRs, and file intersections.
2. Create an Issue with the approved task card: ID, goal, owner, scope, exclusions, dependencies, acceptance, evidence, risks, rollback, status, and links.
3. Create a temporary `vibe/<short-slug>-<suffix>` branch from the verified base.
4. Change only approved paths and add applicable tests or validation with the change.
5. Run the narrowest useful checks, then applicable CI; record actual commands, environments, SHAs, logs, and limitations.
6. Open a draft PR and request a separate QA review.
7. Resolve every blocking finding and repeat the affected checks and review.
8. Obtain human review and the required merge permission.
9. Recheck merge readiness, merge without adding scope, verify the resulting `main`, and record post-merge evidence.

## Evidence rules

Use `PASS`, `FAIL`, `NOT RUN`, `UNAVAILABLE`, `PARTIAL`, `NOT APPLICABLE`, and `STALE` according to [acceptance and evidence](../quality/ACCEPTANCE.md). Every result links to the checked SHA and raw evidence. Unknown results remain unknown; documentation-only changes do not require unrelated native builds, but they do not bypass applicable required CI.

## Review and merge readiness

Merge is mechanical only when all applicable conditions hold:

- the acceptance criteria are satisfied or explicitly deferred by the owner;
- the reviewed head SHA equals the current PR head SHA;
- required checks pass on that SHA;
- human approval exists after the latest commit;
- no blocking QA finding, unresolved review thread, or merge conflict remains;
- the branch is up to date with its base;
- Phase 1 has separate explicit owner permission immediately before the protected-branch write;
- squash merge preserves the required linear history.

A new commit after review invalidates the affected approval and checks. Do not add scope, rewrite the reviewed diff, or bypass a gate to make merge succeed.

## Launch matrix

| Start | Phase 1 status | Result |
| --- | --- | --- |
| Manual Vibe run | Active | One approved Issue through the lifecycle above |
| `ai-triage` label | Proposed for Phase 2 | PM prepares a task card; no implementation |
| `ai-implement` label | Proposed for Phase 2 | Developer starts only after owner approval of the card |
| PR opened, reopened, or synchronized | Proposed for Phase 2 | QA and duplicate-candidate review |
| CI completion | Proposed for Phase 2 | Evidence update and merge-eligibility evaluation |

Phase 2 labels, webhooks, triggers, deployments, and credentials are not created or activated by this document.

## Duplicate policy

Duplicate handling is **mark-only**. Add `duplicate-candidate` when that label is available, attach the comparison and canonical Issue or PR link, and wait for the owner. Similar titles or file lists are insufficient for closure. Phase 1 never closes duplicate Issues or PRs automatically and never rewrites commits or branch history.

## Phase 2 gate

Phase 2 requires a separate approved plan, an infrastructure decision, a shared GitHub App credential, webhook configuration, and explicit ruleset approval. The target mode is one independent human approval followed by squash auto-merge after all required gates. The automation identity must not inherit the owner's ruleset bypass. Managed deployment quotas, connector identity, sandbox sharing, and evaluation availability must be verified before implementation.

## Rollback

Rollback for this documentation pilot is a revert of the pilot commit after owner review. No database, migration, artifact, release, or production configuration rollback is involved.
