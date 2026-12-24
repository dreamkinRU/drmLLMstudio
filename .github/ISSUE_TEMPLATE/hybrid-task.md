---
name: Hybrid Studio task
about: Owner-approved task card for evidence-based hybrid delivery
title: "[Hybrid] "
---

## Task card

- **ID:** REQUIRED
- **Goal:** REQUIRED
- **Accountable owner:** REQUIRED
- **Base SHA:** REQUIRED
- **Status:** Draft / Ready / In Progress / Review / Blocked / Accepted
- **Priority:** REQUIRED

### Approved scope

- **Allowed paths:** REQUIRED
- **Exclusions:** REQUIRED
- **Permissions:** branch / commits / draft PR / other explicitly granted permission
- **Protected actions:** no merge, force-push, branch deletion, ruleset changes, release, or automatic closure without separate owner approval
- **Existing PRs to preserve:** REQUIRED

### Dependencies and contracts

- **Prerequisites:** REQUIRED
- **Dependent tasks:** REQUIRED or none
- **Decision, requirement, and rule links:** REQUIRED
- **Typed interfaces or documentation contracts:** REQUIRED or not applicable

### Acceptance criteria

- [ ] Criterion 1 with an observable result
- [ ] Criterion 2 with an observable result
- [ ] Criterion 3 with an observable result

### Test cases and commands

- **Cases:** positive, negative, boundary, regression, and recovery cases as applicable
- **Commands:** exact commands and required environment
- **Scope justification:** why each applicable gate is required and why unrelated gates are not required

### Evidence

- **Base and head SHA:** REQUIRED before completion
- **Issue, commit, PR, file, and CI links:** REQUIRED before completion
- **Results:** `PASS`, `FAIL`, `NOT RUN`, `UNAVAILABLE`, `PARTIAL`, `NOT APPLICABLE`, or `STALE` with a reason
- **Unknowns and limitations:** REQUIRED or none

### Risks and rollback

- **Risks:** REQUIRED
- **Rollback:** exact revert, restore, or recovery procedure
- **Data and migrations:** REQUIRED or not applicable

### Review and merge

- **QA reviewer and review link:** REQUIRED before owner review
- **QA findings and resolutions:** REQUIRED or none
- **Human reviewer:** REQUIRED before merge
- **Reviewed head SHA:** REQUIRED; a new commit invalidates the previous review
- **Merge permission:** explicit owner decision and timestamp
- **Merge method:** squash unless another method is explicitly approved

### Duplicate candidates

- **Candidate PRs or Issues:** mark only; do not close automatically
- **Canonical item and comparison:** REQUIRED for every candidate
- **Owner decision:** REQUIRED before any closure
