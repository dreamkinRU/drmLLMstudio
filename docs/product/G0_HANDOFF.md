# G0 handoff and review packet — prepatch #1
Status OPEN. Core-side document reconciliation completed; independent role acceptance, Owner decision and permissions pending. Sources: [MTS](../SPECIFICATION.md), [integration](../INTEGRATION.md), [contracts](../contracts/CONTRACTS.md), [rules](../quality/RULES.md), [G0 review](../quality/G0_REVIEW.md), [task registry](TASKS.md), [Visual Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2). One existing [PR #3, prepatch #1](https://github.com/dreamkinRU/drmLLMstudio/pull/3), no new PR/merge.
## 1. Review and decision packet
| Gate record | Proposed accountable role | Required result | Current status |
|---|---|---|---|
| PREP-04 role appointments | Owner/PM | PM identity, delegate scope, one accountable owner per task, independent reviewers with actual rights | OPEN |
| PREP-04 GitHub protection | Owner/admin/CI | main protected, scope-based required checks, independent review, no unauthorized merge; actual read-back | FAIL: main unprotected, checks off at read; rulesets returned empty |
| PREP-04 Projects setup | PM | project, issue status/fields/ownership, scoped access, dependency view | OPEN, not created |
| PREP-01 draft registry | Core | 109 decisions, requirement IDs and DAG, historical open IDs preserved | Draft published; structural checks only |
| PREP-02 Core/Visual joint review | Visual + Core | reconcile CC/SI and rendering boundaries, rule applicability, conflict dispositions | Core-side comparison complete; Visual approval pending |
| PREP-03 contracts | Contracts | accepted semantic revision, fixtures and compatibility plan; security/policy review | Draft, pending |
| PREP-05 Owner acceptance | PM/Owner | exact reviewed revision, all critical document dispositions, accepted rule/test plan, evidence links and role sign-offs | OPEN |
| Permission to implement | Owner | explicit scope/authorization after G0 | Not granted |
No physical GPU or OS benchmark is required to sign a document G0; verified native results are mandatory later before the claimed feature/operation. Do not waive applicable protections. No claim independent review by repeating own check.
## 2. Concrete review request — Visual
Review PR #3 against Issue #2 and the current Visual specification; answer APPROVE / CHANGES REQUIRED with exact file/section and evidence. Confirm CC-01…08/10 and SI-01…09 transcription, CC-09/SI-10 unknown status, S11-09 release supersession, .drmskin and prototype path. Validate command authorization/challenge, stream snapshots, telemetry and render budget, settings revision/ownership, runtime/studio boundary and full VIS-01…08 traceability. Provide drmRender source artifact/hash/test commands/logs and scope; independently reproduce browser tests if available; clearly mark native/GPU/LLM NOT RUN. Do not modify Core/Contracts without assignment; no merge.
## 3. Other reviewers
- Contracts: check prepare/confirm/execute internal semantics, operation/generation states, idempotency, stream epoch/replay/snapshot, typed settings and capability DTO; produce golden fixture plan before shared contract acceptance.
- Platform/Security: exact executable trust before isolation probes, backend-specific policy proofs, real Windows and GPU constraints, filesystem identity, Tauri IPC boundary; distinguish proposed and verified.
- QA/CI: test case mapping, DAG and actual branch protection; acceptance thresholds and reproducibility. No runtime evidence fabricated.
- PM: nominate actual identities via Owner, configure Projects/Issues only with permission, record sign-offs and escalate unresolved conflicts.
## 4. Owner/admin decision packet (not implementation authorization)
Confirm actual PM and delegated role assignments; authorize administrative configuration if desired. Set protected main with required PR/review, no unauthorized direct writes/force/deletes, applicable required checks and independent reviewers. Specific options depend on actual GitHub plan/rights and CI definitions; define and verify required check names before making them mandatory, not a bypass for pending work. Repository read-only check 2026-12-09: protected=false, required checks off, accessible rulesets=[]; workflow enumeration unavailable through connector. Actual config not modified. 
Only accept/merge reviewed documentation revision after applicable checks and separate permission; merge is not a release or G0 proof by itself. 
## 5. Pending evidence and unknowns
CC-09/SI-10 exact historical wording unavailable; not blockers for First Console if explicitly dispositioned without inventing scope. Exact original individual rule ID texts and Visual/Contracts/Platform/Security sign-off pending. Renderer browser prototype author-reported, artifact/logs not verified here. Hardware passport, concrete reference models, exact dependency versions/wire/DDL/limits and runner safety are task-level prerequisites; no new technology vote required. 


## Fast-track PM kickoff packet (proposed, no appointments)
Use PR #3 Conversation as single review ledger until Projects is configured. Do not start a parallel PR. PM to record exact head SHA and use [this PR](https://github.com/dreamkinRU/drmLLMstudio/pull/3) in every handoff. Parallel review requests: Visual (CC/SI and both alpha artifacts, auto-apply boundary); Contracts (semantic DTO review/fixture plan); Security/Platform (trust/isolation and automation authority); QA/CI (traceability and actual required checks); Owner/admin (named PM/delegation and branch protection). Each replies APPROVE or CHANGES REQUIRED with exact revision, file/line, evidence and residual risk. PM consolidates dispositions; no self-approval. Only unresolved material product decisions go to Owner. Before G0, PM accepts task-level deferrals explicitly, confirms prerequisites and records independent sign-offs. Then separate merge and implementation permission. No agent has been assigned or launched by this document.


## Parallel preparation without waiting for review
Core has prepared [first slice task cards](FIRST_SLICE_CARDS.md) and [32 golden fixture scenarios](../contracts/FIXTURE_PLAN.md) while independent acceptance is pending. CORE-02 now follows CORE-01 to avoid concurrent workspace ownership. This is not a permanent PM appointment or an override of protected main/G0 requirements. Continue non-executing preparation and reconcile new findings; no self-approval. Only actual reviewer/owner records can close mandatory sign-offs.