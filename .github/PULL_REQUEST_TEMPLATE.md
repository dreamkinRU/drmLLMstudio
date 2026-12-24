## Summary

- Concise bullets describing the user-visible or engineering result

## Issue and exact scope

- **Issue:** #REQUIRED
- **Base SHA:** REQUIRED
- **Approved paths:** REQUIRED
- **Changed paths:** REQUIRED; explain every difference from the approved scope
- **Exclusions confirmed:** application / native / security / CI / ruleset / release / migrations as applicable
- **Protected actions:** no merge, force-push, branch deletion, ruleset changes, release, or automatic closure without separate owner approval

## Verification

| Check | Command or evidence | Result | SHA, run, or log |
| --- | --- | --- | --- |
| Diff validation | `git diff --check` | NOT RUN | REQUIRED |
| Acceptance criteria | exact check | NOT RUN | REQUIRED |
| Regression checks | exact check or not-applicable reason | NOT RUN | REQUIRED |

Use `PASS` only for an executed successful check. Use `FAIL`, `NOT RUN`, `UNAVAILABLE`, `PARTIAL`, `NOT APPLICABLE`, or `STALE` with a reason; never replace an unavailable check with a claim of success.

## Evidence

- **Commit:** REQUIRED
- **Changed files:** direct links
- **CI runs and logs:** direct links or not-applicable reason
- **Unrun checks and limitations:** REQUIRED or none
- **Secrets and unrelated changes:** confirmed absent

## Review

- **QA reviewer and review link:** REQUIRED
- **QA findings:** blocking / non-blocking / none
- **Resolutions:** links to fixes and repeated checks
- **Human reviewer:** REQUIRED before merge
- **Reviewed head SHA:** REQUIRED
- **Commits after review:** none required; otherwise repeat the affected review and checks

## Merge readiness

- [ ] Every acceptance criterion is satisfied or explicitly deferred by the owner
- [ ] Required checks pass on the reviewed head SHA
- [ ] Human approval is present after the latest commit
- [ ] No unresolved review threads or merge conflicts remain
- [ ] The branch is up to date with the base branch
- [ ] Separate owner merge permission is recorded for Phase 1
- [ ] Squash merge preserves linear history

After all applicable boxes are checked, merge is a mechanical operation; do not add scope or rewrite the reviewed change during merge.

## Risks and rollback

- **Risks:** REQUIRED
- **Rollback:** exact revert or recovery procedure
- **Post-merge verification:** exact `main` checks and evidence links

## Dependencies and duplicate candidates

- **Dependencies:** REQUIRED or none
- **Duplicate candidates:** mark only with evidence and a canonical link; do not close automatically
- **Existing PRs preserved:** REQUIRED
