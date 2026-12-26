# Authoritative development state

GitHub is the only authoritative source for current `main`, open PRs, issues, releases and Actions runs. Static handoffs and checkpoints are historical evidence, never current assignments.

At the start of every session, query the actual state before choosing work:

```bash
gh api repos/dreamkinRU/drmLLMstudio/commits/main --jq '.sha'
gh pr list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh issue list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh run list --repo dreamkinRU/drmLLMstudio --limit 30
```

Do not copy these values into a new file marked as an eternal or actual checkpoint. Record evidence in the task PR or issue with direct links to the exact SHA and run. `docs/engineering/LEAD_MASTER_HANDOFF.md` and older checkpoint documents are history only.

## Task classes

- **Lightweight**: docs-only changes, or a PR labeled `small` whose changed paths are accepted by `tools/engineering/scope_gate.py`. Run `Scope / Route` and the applicable cheap checks. Do not run full Fast/Production and do not create a checkpoint for every commit.
- **Standard**: ordinary code changes outside the lightweight route. Run the applicable Fast/targeted checks and review; existing full-route Production gates remain, but the Strict evidence packet is not required. A small edit that should avoid full CI must first qualify for the Lightweight route through the classifier and `small` label.
- **Strict**: release or security changes. The complete Definition of Done, independent review, exact-head evidence, owner acceptance and applicable physical/native gates remain mandatory.

The classifier fails closed to full CI when the diff cannot be read. Workflows execute the classifier from the base SHA, not from the PR head; during the initial bootstrap, when the base does not contain it yet, the route is deliberately full. The `small` label never overrides sensitive paths, including native runtime, trust/security, release files, contracts, lockfiles, engineering automation and workflow definitions. Docs-only Strict tasks keep strict review/evidence but use the lightweight documentation checks rather than meaningless compilation.

Evidence reports carry `route=lightweight` or `route=full`. Lightweight full gates are `NOT_APPLICABLE`, and `finalize_ci_evidence.py` accepts only `route=full`; use the Scope run for lightweight acceptance instead of waiting for full gates.

After the classifier reaches `main`, validate the trusted-base route with a docs-only PR whose base contains `tools/engineering/scope_gate.py`. Record the exact base/head and Scope run in that PR; do not create a static checkpoint or treat the bootstrap full run as lightweight evidence.

CodeQL default setup and repository rulesets are GitHub settings, not files in this repository. Their path filters and required-check mapping must be reviewed separately by the owner when this routing is enabled; do not represent a skipped full check as a full PASS.

## Owner one-time setup

Create the optional label used by the classifier:

```bash
gh label create small --repo dreamkinRU/drmLLMstudio --color 0e8a16 --description "Lightweight route; sensitive paths still require full CI"
```

Map `Scope / Route` as the lightweight required gate while preserving the existing full gates for Standard/Strict work. Do not remove full gates globally: use an aggregate or conditional required-check policy. Configure CodeQL path filters separately for documentation-only changes. Until these external settings are changed, a skipped or missing required full check remains a merge blocker, not a PASS.
