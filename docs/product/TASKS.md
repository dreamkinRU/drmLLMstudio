# Engineering Task Registry — MTS 0.2

PROPOSED; no assignments, Issues or code created by this documentation change. Supersedes provisional scheduling in [Core implementation](../core/IMPLEMENTATION.md) once accepted. [Requirements](../REQUIREMENTS.md) · [Acceptance](../quality/ACCEPTANCE.md) · [PM](PRODUCT_MANAGER.md).

| ID | Gate | Задача | Предлагаемый accountable role | Зависимости | Критерий |
|---|---|---|---|---|---|
| PREP-04 | G0 | Предварительные назначения PM, reviewers, права и scope | PM | — | Владелец назначил конкретных ответственных; draft scope, реальные permissions отдельно |
| PREP-01 | G0 | Draft MTS, индекс решений и review plan | Core | PREP-04 | 109 решений сверены; черновик, не финальное принятие |
| PREP-02 | G0 | Joint Review Core–Visual | Visual | PREP-01 | Core/Visual/Platform/Security sign-offs, conflicts tracked |
| PREP-03 | G0 | Shared semantic contract | Contracts | PREP-02 | Владельцы приняли versioned semantics, fixtures, error/operation/stream/settings |
| PREP-05 | G0 | Final MTS и closure record | PM | PREP-01,PREP-02,PREP-03,PREP-04 | Owner acceptance, critical dispositions, DAG, review/rights/evidence; разрешение реализации отдельно |
| CORE-01 | G1 | Cargo Workspace и Runtime | Core | PREP-05 | Native build, no model boot, fitness tests |
| CORE-02 | G1 | Typed Operation/Error Contract | Contracts | CORE-01 | Generated TS, states/idempotency/confirmation negative tests |
| CORE-03 | G1 | SQLite и Storage Worker | Core | CORE-01,CORE-02 | DDL, durable transactions, migrations, disk-full/crash |
| CORE-04 | G1 | Typed Composition Root | Core | CORE-01,CORE-02,CORE-03 | Explicit dependencies, bounded lifecycle, shutdown |
| CORE-05 | G1 | Policy Engine baseline | Security | CORE-02 | Deny default, broker scopes, confirmation/replay |
| CORE-06 | G1 | Hardware Discovery | Platform | PREP-05 | Actual hardware passport, unknown vs zero |
| CORE-07 | G1 | Resource Reservation Contract | Core | CORE-06,CORE-02 | Atomic reservation race, observed budget reconciliation |
| CORE-08 | G1 | Worker Supervisor | Core | CORE-04,CORE-05,CORE-07 | Owned process lifecycle, activity-aware health, bounded cleanup |
| SEC-01 | G2* | Verified sandboxrs-windows profile | Security | CORE-08,TRUST-01 | Positive/negative OS tests, actual token/job/ACL/handles; fail closed |
| TRUST-01 | G2* | Baseline binary trust / supply verification | Security | CORE-05 | Pin provenance/hash/build, verify actual executable/dependencies before execution; policy for fixture |
| REF-BASE | G2 | Minimal reference artifact and native baseline plan | QA | CORE-06,TRUST-01,SEC-01 | Verified artifact/license/hash, fixed prompt/template/profile/workload, pinned native harness; measured native run before G3 |
| LLM-01 | G2 | Hybrid Framed Protocol | Contracts | CORE-08,CORE-02 | Pinned wire, handshake, bounds, cancel priority, fuzz |
| LLM-02 | G2 | llama-cpp-2 adapter | Core | LLM-01,TRUST-01,SEC-01,REF-BASE | Verified executable, real probe/smoke in applicable protection; capabilities |
| LLM-03 | G2 | Manual GGUF registration | Core | CORE-03,CORE-05,SEC-01,TRUST-01 | Actual file identity and mutation tests, no unauthorized copy |
| LLM-04 | G2 | Load/unload | Core | LLM-02,LLM-03,CORE-07 | Actual protected load/unload, OOM, identity check |
| LLM-05 | G2 | Native generation and cancel smoke | Core | LLM-04,REF-BASE | Fixed engineering prompt/snapshot only, actual output and native baseline; no user chat |
| CHAT-01 | G3 | Adaptive Streaming | Core | LLM-05 | Ordered canonical text, replay/snapshot/reconnect/terminal tests |
| CHAT-02 | G3 | Portable Conversation | Core | CORE-03,LLM-05 | Durable session/history, restore != live context |
| CHAT-03 | G3 | Priority Context Builder | Core | CHAT-02 | Native token budget/template, excluded history visible |
| CHAT-04 | G3 | Generation Profiles | Core | LLM-02,LLM-03 | Immutable snapshot, provenance, unsupported fields explicit |
| CHAT-05 | G3 | Adaptive Checkpoints | Core | CHAT-01,CHAT-02 | Durable prompt, watermark, fault injection, slow storage/disk full |
| CHAT-06 | G3 | User generation readiness gate | Core | CHAT-01,CHAT-02,CHAT-03,CHAT-04,CHAT-05,CORE-05 | Reject user generate before durable prompt, valid context/profile and policy; cancel race, budgets |
| VIS-BASE | G3 | Minimal Visual Runtime/Console | Visual | PREP-03 | Real components, fixtures marked, reference comparison/accessibility |
| PLAT-01 | G3 | Tauri/WebView2 shell and IPC | Platform | CORE-02,CORE-04 | Scoped native shell, safe commands, read-only metrics |
| VIS-INT-01 | G3 | Real console integration | Visual | CHAT-06,VIS-BASE,PLAT-01 | Actual model chat, errors, cancel, history/reconnect |
| QA-01 | G3 | First Console acceptance | QA | VIS-INT-01,REF-BASE,LLM-05 | Real native baseline and UI evidence, no safety blockers |
| RES-01 | G4 | Strata static research parallel | Core | PREP-03 | API/license/capability analysis; execution requires separate verified trust/isolation |
| ENG-03 | G4 | Verified Engine Packages | Security | TRUST-01,CORE-05 | Versioned signed manifest, stage/verify/activate/LKG |
| ENG-01 | G4 | Strata integration | Core | RES-01,LLM-01,TRUST-01,SEC-01,ENG-03 | Applicable verified build/profile, actual contract tests |
| ENG-02 | G4 | mistral.rs integration | Core | ENG-01,TRUST-01,SEC-01,ENG-03 | Applicable verified build/profile, measured baseline |
| MOD-01 | G4 | Deep System Discovery + Model Passport | Core | LLM-03 | Bounded on-demand search, structured formats/provenance/read-only |
| MOD-02 | G4 | Universal Catalog Adapters | Core | MOD-01 | Local-first, remote consent/policy, revisions |
| MOD-03 | G4 | Resumable Download Manager | Core | MOD-02,CORE-05 | Resume validators, hash/size, staging, cancel/recovery |
| QA-02 | G4 | Cross-Engine Acceptance | QA | ENG-01,ENG-02 | Independent baselines, honest capabilities; not G4 closure |
| G4-CLOSE | G4 | Reference Platform scope aggregation | QA | QA-01,QA-02,MOD-01,MOD-02,MOD-03,ENG-03 | All applicable G4 requirements and scope evidence, not merely cross-engine tests |
| DOM-01 | G4+ | Provider Manager / Universal LLM Router | Core | CORE-05,LLM-01 | Provider profiles/vault refs, deterministic capability/resource/policy filtering, manual selection, no silent cloud/paid fallback |
| DOM-02 | G4+ | Prompt Manager / Usage & Quota | Core | CHAT-06,DOM-01 | Versioned prompts, usage provenance, unknown costs, limits, no automatic paid retry |
| OPT-01 | G5 | Benchmark Lab expanded versioned suite | QA | QA-01,REF-BASE | Multi-tier manifests, repeatable native/UI benchmarks |
| OPT-02 | G5 | Quality Regression Suite | QA | OPT-01 | Token/template parity, fixed workloads, quality thresholds |
| OPT-03 | G5 | Measured CPU/GPU/tensor/cache/IO profiles | Core | OPT-01,OPT-02 | Bounded native comparisons, no hidden quality change |
| OPT-04 | G5 | Resource Simulator | Core | OPT-03 | Measured/estimated/unknown/stale, calibrate actual |
| OPT-05 | G5 | Bounded Multi-Objective Optimization | Core | OPT-02,OPT-03,OPT-04 | Quality constraints before ranking, explicit approval |
| VIS-REND | G5 | Universal Adaptive Hybrid Rendering integration | Visual | QA-01,OPT-01 | Source revision, independent tests/native active inference, no silent visual degradation |
| VIS-FULL | G6 | Visual domain epics VIS-01…08 | Visual | VIS-BASE,VIS-INT-01 | Trace each original Visual roadmap epic and settings scope; separate cards/test cases, not a single implementation task |
| SEC-02 | G6 | MXC alternate backend | Security | SEC-01 | Independent profile proof, GPU/network checks, no silent fallback |
| PLG-01 | G6 | Universal Plugin Platform / DPS | Core | CORE-05,SEC-01,ENG-03 | Signed prod, dev isolation, permissions, lifecycle, LKG |
| REC-01 | G6 | Independent drmRecovery | Recovery | CORE-03,CORE-05 | Independent launch, restore test, journal/LKG |
| REL-01 | G6 | Controlled Updates | Platform | REC-01,ENG-03 | Verified package, migrations, staged update/rollback |
| QA-03 | G6 | Production Acceptance | QA | G4-CLOSE,DOM-02,OPT-05,VIS-REND,VIS-FULL,SEC-02,PLG-01,REC-01,REL-01 | All mandatory full platform release scope evidence, independent security/recovery review |

G2* protection and exact binary trust must precede every actual execution or untrusted parsing, including reference harness, Strata and mistral.rs. SEC-01 applies to actual backend profile, not a generic proof. Approved trusted fixture under explicit policy only; no silent downgrade. Static research not blocked. G2 is engineering smoke only; CHAT-06 gates user API. REF-BASE prepares early fixture and plan; LLM-05 records measured native baseline before QA-01. OPT-01 expands, never blocks early G3. G4-CLOSE aggregates all listed gate requirements; QA-02 only cross-engine. DOM-01/02 and VIS-FULL are scope epics, further contract cards needed. If Strata infeasible, escalate order to owner. Exact technical dependencies and scopes refined before assignment, no hidden authority.
G0 cards: PREP-04 appointments/roles and actual rights evidence; PREP-01 draft scope, index, 109 decisions; PREP-02 integration conflicts, sign-offs and renderer artifact or explicit missing; PREP-03 semantic version and fixture/compatibility plan; PREP-05 owner acceptance and closure record. No production code, GitHub setup or merge inferred from these cards. First vertical tasks CORE-01…08/SEC-01/TRUST-01/REF-BASE/LLM-01…05/CHAT-01…06: exact paths, commands, limits, dependency versions, negative tests and rollback in task card before work. VIS-BASE/PLAT-01 in parallel by shared contract.

Isolation probe must itself be a verified executable: TRUST-01 precedes SEC-01. No runtime execution implied by G0. PREP-02 uses [Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2) reconciliation; PREP-04/PREP-05 use [individual rules](../quality/RULES.md) and [handoff](G0_HANDOFF.md).

CORE-01 creates workspace/runtime foundation and registers no empty shared crate; CORE-02 adds shared DTO crate after workspace acceptance, with Contracts owning its content. This removes concurrent ownership of root workspace registration; Platform/Visual work can still proceed in parallel where prerequisites allow. [First slice cards](FIRST_SLICE_CARDS.md) and [fixture plan](../contracts/FIXTURE_PLAN.md) provide proposed execution criteria.