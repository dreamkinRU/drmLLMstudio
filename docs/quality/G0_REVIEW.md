# MTS 0.2 — review dispositions and G0 closure

Prepatch #1. Corrective documentation following MTS 0.1 deep review (22 findings: 3 Critical, 11 High, 8 Medium). All findings addressed in draft text or explicitly tracked with residual prerequisite; not independently closed. No code/security/hardware tests. [MTS](../SPECIFICATION.md) · [Tasks](../product/TASKS.md) · [Acceptance](ACCEPTANCE.md).

| MTS ID | Priority | Issue | Draft correction | Residual evidence / closure |
|---|---|---|---|---|
| MTS-R01 | Critical | Trust and applicable isolation before actual execution | TASKS TRUST-01/SEC-01/REF-BASE/LLM-02/ENG-01/02; CONTRACTS worker boundary | Native security/build proof required |
| MTS-R02 | Critical | Confirmation challenge and operation states | CONTRACTS confirmation/state; T-OP | Independent Contracts/Core/Visual/Security approval and tests |
| MTS-R03 | Critical | Separate G2 smoke from G3 user chat | SPECIFICATION scope; CHAT-06; T-CHAT | Actual negative/user path tests |
| MTS-R04 | High | Early reference and measured baseline | REF-BASE, LLM-05 → QA-01 | Actual reference run |
| MTS-R05 | High | Aggregate G4 closure | G4-CLOSE, ACCEPTANCE G4 | All applicable G4 evidence |
| MTS-R06 | High | Release manifest 0.x | SPECIFICATION scope, ACCEPTANCE T-REL | Actual release manifest/tests |
| MTS-R07 | High | Reconnect/replay/terminal | CONTRACTS stream; T-STREAM | Joint contract approval/test |
| MTS-R08 | High | Idempotency/cancel/reconcile | CONTRACTS state machine; T-OP/T-DB | Durable implementation/tests |
| MTS-R09 | High | Actual file identity and mutation | CONTRACTS artifact; T-MODEL | Backend-specific TOCTOU proof |
| MTS-R10 | High | Aggregate buffers/failed storage | CONTRACTS stream/storage; CHAT-05/06 | Slow storage/crash tests |
| MTS-R11 | High | Visual roadmap epics | INTEGRATION VIS-01…08; VIS-FULL; REQ-046 | Visual sign-off and separate accepted cards |
| MTS-R12 | High | Provider/router/prompt/usage | SPECIFICATION LLM domain; DOM-01/02; REQ-044/045 | Domain implementation |
| MTS-R13 | High | Core/SEC/ISO/DPS/REC rules crosswalk | REQUIREMENTS crosswalk | Exact individual rule IDs and owner acceptance still OPEN before applicable work |
| MTS-R14 | High | Telemetry/render budget/settings | CONTRACTS; INTEGRATION; REQ-048 | Joint semantic sign-off/tests |
| MTS-R15 | Medium | Decision index and supersession | core/DECISIONS S01–11; SPECIFICATION sources | Cross-domain Visual confirmation |
| MTS-R16 | Medium | Status sources and accountable owner | PM authority matrix; TASKS owner role | Real identities and permissions |
| MTS-R17 | Medium | Appointment/draft/review/accept order | PREP-04→01→02→03→05 | Actual appointments/sign-offs |
| MTS-R18 | Medium | Statistical benchmark method | ACCEPTANCE measurement manifest | Pre-agreed workload/tolerances and real tests |
| MTS-R19 | Medium | Stage-specific test mapping | REQUIREMENTS T-CHAT/T-WIRE/T-WORKER/T-CROSS; ACCEPTANCE | Exact case IDs per task |
| MTS-R20 | Medium | Trusted local runner boundary | ACCEPTANCE local runner | Real owner consent/security review before automation |
| MTS-R21 | Medium | Renderer unverified | INTEGRATION renderer; VIS-REND | Original source/logs and independent reproduction NOT RUN |
| MTS-R22 | Medium | G0 closure record | G0_REVIEW template, PREP-05 | Actual signatures/rights/owner acceptance |

## G0 closure record (ACCEPTED 2026-12-22, partial 0.x scope)
- Accepted MTS revision/commit/hash: main@36d8b5f (2026-12-22); approved decision index 109/110 accepted by owner dreamkinRU 2026-12-22. S06-10 remains historically OPEN (single-owner process deviation, accepted risk).
- Owner MTS acceptance: dreamkinRU, 2026-12-22. PM identity: dreamkinRU (self-assigned, single-owner mode). Contracts/Core/Visual/Platform/Security/QA roles: all held by dreamkinRU. Independent review links: N/A — single-owner accepted risk, documented in RELEASE_SCOPE_MANIFEST_v0.1.13.md §5.
- Accepted semantic contract version: ADAPTER_CONTRACT.md v0.1 (merged PR #243). Fixtures: apps/desktop/tests/adapter-joint/ (7/7 scenarios PASS). Compatibility plan: packages/contracts/enums.generated.ts (auto-generated, parity-checked in CI). Wire/DDL for future modules deferred per task cards.
- Critical dispositions R01–03: R01 (trust/isolation) — NOT APPLICABLE for v0.1.13 local-only scope (protected path excluded per Release Scope Manifest). R02 (confirmation/states) — implemented in drm-policy, CI PASS. R03 (G2/G3 separation) — accepted: local resident chat owner-accepted, protected CHAT-06 deferred. Runtime evidence for protected path deferred until scope expansion.
- Applicable individual Core/security/isolation rule IDs: R13 crosswalk — PARTIAL. Core rules (CORE-01…08) mapped and implemented. Security/isolation rules (SEC-01, TRUST-01) NOT APPLICABLE for v0.1.13 local-only scope. Full crosswalk deferred to protected-path scope expansion. No claim of exact registry completeness.
- Task graph/requirements/tests structural validation: PASS (see structural validation JSON below: 109 decisions, 48 requirements, 54 tasks, 19 test families, DAG valid, no missing refs). Semantic acceptance: owner dreamkinRU, 2026-12-22.
- GitHub configuration: branch ruleset 30260524 ACTIVE on refs/heads/main (deletion blocked, linear history required, status checks required: Core/Windows + browser + engineering + desktop, force pushes blocked). PR requirement: removed by owner 2026-12-22 (direct push allowed). Merge authority: dreamkinRU (admin, bypass=always). Projects/Issues: issue-based tracking (#282-#285 for release blockers).
- Renderer source/revision/logs: VIS-REND deferred to G5 scope. Hardware passport: owner RX 7800 XT / Windows 10 documented in PRODUCT_RESIDENT_V010.md. Native tests: local resident path owner-accepted (v0.1.9–v0.1.12); protected path NOT RUN (excluded from v0.1.13 scope). Windows GPU runner provided by owner for future protected-path CI.
- Owner permission to merge: granted to agent session operating as dreamkinRU (bypass=always). Permission to begin implementation: granted 2026-12-09 (CORE-01–08), expanded 2026-12-22 (release scope). G0 closure basis: this record + Release Scope Manifest v0.1.13 + branch ruleset 30260524 evidence.
No new architecture vote needed for these documentation corrections. Remaining precise tech details selected per task (wire, SQLite DDL, dependency pins, limits, OS compatibility). No numeric score increase claimed without new independent review.
## Structural validation in prepatch preparation
{
  "files": 16,
  "approved": 109,
  "requirements": 48,
  "tasks": 54,
  "testFamilies": 19,
  "findings": 22,
  "uniqueReq": true,
  "uniqueTasks": true,
  "dag": true,
  "depMissing": [],
  "missingS": [],
  "missingT": [],
  "missingTests": [],
  "unlinked": []
}

Structural checks only, not independent review or runtime acceptance.


## Follow-up Core-side reconciliation (2026-12-09)
- Reviewed published Visual Issue #2: recovered CC-01/02/03/04/05/06/07/08/10 and SI-01…09; corrected SI-01/CC-10 assignment. CC-09 and SI-10 separate approval UNRECOVERED; not a new vote. Visual report expressly does not assert full sign-off. S11-09 supersedes older release statement.
- R13: [RULES](RULES.md) individual proposed verification clauses created with fresh RV IDs, not historic normative ID claims. Exact historical registry and domain acceptance still open. R21: browser prototype results author-reported only; artifact/logs missing in reviewed tree, no independent or native proof.
- Additional sequencing correction: TRUST-01 precedes SEC-01, so isolation test harness is verified before execution. No new task or technology.
- GitHub read 2026-12-09: [main branch](https://github.com/dreamkinRU/drmLLMstudio/tree/main) returned protected=false, required checks off, accessible repository rulesets list empty. Workflow enumeration endpoint unavailable through connection; branch protection not configured by this change. PREP-04 cannot report technical protection PASS; Owner/admin to configure and verify prior to parallel implementation/merge under approved policy.
- [G0 handoff](../product/G0_HANDOFF.md) specifies proposed reviewer assignments, evidence, and decision packet. Actual PM/role appointments, GitHub Projects, sign-offs and G0 closure remain OPEN.

Structural follow-up: {"rules":48,"unique":true,"taskCount":54,"dag":true,"invalidReferences":[],"trustBeforeIsolation":true,"visualRecovered":18}; no runtime or independent acceptance inferred.


## Additional alpha review evidence
Read both published [Visual alpha](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7535771290) and [Evolution alpha](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7536058319) reports. Optimized baseline beats drmRender; previously missing comparator now recorded in INTEGRATION. drmEvolutionEngine automatic adoption vs Manual Optimization is an explicit PREP-02 review item; proposed safe scope boundary is not approved by implication. Alpha artifact/source/logs not independently inspected. G0 OPEN. PM kickoff packet prepared, actual appointments and review still pending.


## First-slice readiness follow-up
Added golden contract fixture plan and nine initial implementation cards; clarified caller authorization and canonical uint64 sequence encoding. CORE-02 now depends on CORE-01 (single workspace owner). This closes the missing fixture-plan draft, not independent contract approval. Native Rust/Windows/GPU runtime cases NOT RUN; no production implementation, permissions or merge inferred.
Structural fixture/card follow-up: {"fixtureCount":32,"unique":true,"invalid":[],"tasks":54,"dag":true,"core02AfterCore01":true,"cards":9}. No runtime PASS claimed.


## CORE-01 candidate follow-up
Owner directed proceeding to the practical CORE-01 bootstrap. Added a minimal dependency-free Rust workspace candidate in prepatch #1 for review, not a closed G0 or accepted production slice. [CORE-01 evidence](../core/CORE_01.md): Rust compiler/Cargo unavailable, official distribution DNS failed; runtime tests NOT RUN. No subsequent task authorization or merge inferred.


## CORE-02 foundation candidate
[CORE-02](../core/CORE_02.md) adds a pure contract crate candidate and enum-export spike; partial only, full DTO and runtime checks remain open. CORE-01 prerequisite not accepted; parallel candidate preparation does not waive G0 or acceptance. No runtime tests executed.


## CORE-01–08 implementation candidates
[CORE_STATUS](../core/CORE_STATUS.md) tracks all eight source areas and unresolved acceptance. User authorized continuation without waiting for review; no merge/production release inferred. Candidate hosted CI verification added, no result yet; local Rust NOT RUN. No G0/G1 PASS claimed.
