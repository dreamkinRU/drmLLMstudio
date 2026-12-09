# Реестр требований и прослеживаемость — MTS 0.2

PROPOSED wording/traceability. 109 утверждённых S-ID; REQ-001–043 сохраняются, REQ-044–048 уточняют ранее выбранные функции и review fixes, не новые голосования. [Decisions](core/DECISIONS.md) · [Tasks](product/TASKS.md) · [Acceptance](quality/ACCEPTANCE.md).

| ID | Требование | Основание | Задачи | Тесты | Gate |
|---|---|---|---|---|---|
| REQ-001 | Rust-first standalone React/TS/Tauri2, modular workspace, no legacy inheritance | S05-01,S06-02,S10-01 | CORE-01 | T-ARCH | G1 |
| REQ-002 | Fitness, typed composition, one owner, lazy bootstrap, bounded hybrid communication, domain state | S05-02,S05-03,S05-05,S05-06,S05-09,S06-01 | CORE-04 | T-ARCH | G1 |
| REQ-003 | Rust source of truth, typed operations/errors/idempotency/cancellation | S05-04,S05-07,S07-01,S11-07 | CORE-02,PREP-03 | T-OP,T-ARCH | G0/G1 |
| REQ-004 | Universal native/process/API integration, honest capabilities, no kernel rewrite | S01-01,S03-03,S06-03 | LLM-02,ENG-01,ENG-02 | T-WORKER,T-WIRE,T-CHAT,T-CROSS | G2/G4 |
| REQ-005 | llama-cpp-2 first; Strata parallel research then mistral.rs | S01-10,S02-01,S02-02,S04-10 | LLM-02,RES-01,ENG-01,ENG-02,QA-02 | T-WORKER,T-CHAT,T-CROSS | G2/G4 |
| REQ-006 | Versioned verified engine packages, binary trust before execution, staged activation | S02-03,S04-05,S09-08 | TRUST-01,ENG-03 | T-SUPPLY | G2/G4 |
| REQ-007 | Worker per local instance, persistent model, per-model scheduler, graceful cancel/owned escalation | S03-01,S03-02,S03-05,S03-06 | CORE-08,LLM-04,LLM-05 | T-WORKER | G2 |
| REQ-008 | Typed control and adaptive data, bounded hybrid framed protocol | S03-04,S07-04 | LLM-01 | T-WIRE | G2 |
| REQ-009 | Adaptive flush, lossless canonical text, replay/snapshot fallback, bounded reconnect | S01-02,S03-07,S06-05,S07-08 | CHAT-01 | T-STREAM | G3 |
| REQ-010 | SQLite/rusqlite/storage worker, relational schema, durable prompt and checkpoints | S01-03,S03-08,S07-03,S07-09 | CORE-03,CHAT-05,CHAT-06 | T-DB,T-CHAT | G1/G3 |
| REQ-011 | Portable history/lightweight restore, actual live context separate | S03-10,S04-09 | CHAT-02 | T-CHAT,T-DB | G3 |
| REQ-012 | Native tokenizer/template, controlled context, priority messages and visible omissions | S02-04,S02-08,S07-07 | CHAT-03 | T-CHAT | G3 |
| REQ-013 | Immutable snapshot, model-aware profiles before user generation | S05-08,S07-06 | CHAT-04,CHAT-06 | T-CHAT | G3 |
| REQ-014 | Verified prefix reuse and native cache policy | S01-07,S03-09,S08-06 | OPT-03 | T-CHAT,T-PERF | G5 |
| REQ-015 | Multi-format bounded readers, progressive verification, actual file identity, no unsafe parsing | S01-04,S02-05,S07-02,S09-07 | LLM-03,MOD-01 | T-MODEL,T-ISO | G2/G4 |
| REQ-016 | On-demand deep discovery/manual registration/read-only external/no automatic mutation | S04-01,S04-02 | LLM-03,MOD-01 | T-MODEL | G2/G4 |
| REQ-017 | Universal catalog/resumable download, reqwest+rustls, offline first | S01-09,S04-03,S04-04 | MOD-02,MOD-03 | T-MODEL,T-SUPPLY | G4 |
| REQ-018 | Flexible storage roots, layered config and vault refs | S04-06,S04-07 | CORE-03,CHAT-04 | T-DB,T-OP | G1/G3 |
| REQ-019 | Controlled switching/atomic logical reservations/no foreign process kill | S06-04,S07-05 | CORE-07,LLM-04 | T-RES,T-WORKER | G2 |
| REQ-020 | Hybrid VRAM/RAM, measured tensor placement, no mandatory SSD | S01-05,S02-06,S08-03 | OPT-03 | T-RES,T-PERF | G5 |
| REQ-021 | sysinfo/native GPU, bounded tracing, measured CPU/GPU profiles | S02-07,S02-09,S08-01,S08-02 | CORE-06,OPT-03 | T-RES,T-PERF | G1/G5 |
| REQ-022 | Native expert cache, measured speculation and memory loading | S08-04,S08-07,S08-08 | OPT-03 | T-PERF | G5 |
| REQ-023 | Quality-aware quantization and measured quality-to-memory | S01-06,S08-05 | OPT-02,OPT-03 | T-PERF | G5 |
| REQ-024 | Manual bounded multi-objective optimization; calibrated simulator | S08-10,AEP prior | OPT-04,OPT-05 | T-PERF | G5 |
| REQ-025 | Quality/performance gates, tiered versioned suite and early reference | S01-08,S02-10,S07-10,S11-05 | REF-BASE,LLM-05,OPT-01,OPT-02 | T-PERF,T-CHAT | G2/G3/G5 |
| REQ-026 | Performance-isolated UI and hybrid renderer, no hidden quality loss | S08-09,Design rendering | VIS-BASE,VIS-REND | T-UI,T-PERF | G3/G5 |
| REQ-027 | Declarative .drmskin, runtime/studio, semantic colors, editors/layout/accessibility | Design Issue #2 CC-01/02/03/04/08,SI-01…09,Visual Architecture | VIS-BASE,VIS-FULL | T-UI | G3/G6 |
| REQ-028 | Commands/notifications/watchdog/read-only telemetry/shared contracts | Design Issue #2 CC-05/06/07/10,S11-07 | PREP-02,PREP-03,VIS-INT-01,VIS-FULL | T-OP,T-UI | G0/G3/G6 |
| REQ-029 | Rule registry, fitness, Visual Auditor/Validator, protected core rules | S06-08,Design Auditor | PREP-04,CORE-01,VIS-BASE,VIS-FULL | T-ARCH,T-UI | G1/G6 |
| REQ-030 | Policy/confirmation/vault/brokers/least privilege/no silent cloud or LLM authority | Security prior | CORE-05,PLAT-01 | T-OP,T-ISO | G1/G2 |
| REQ-031 | Verified sandboxrs/default and MXC alternate; fail closed, separate code/data trust | S09-06,ISO prior | SEC-01,SEC-02,TRUST-01 | T-ISO,T-SUPPLY | Before untrusted/G6 |
| REQ-032 | DPS signed prod/isolated dev, permissions/lifecycle/verified supply chain | S09-08,DPS prior | PLG-01,ENG-03 | T-PLUGIN,T-SUPPLY | G6 |
| REQ-033 | Independent drmRecovery, actual restore verification, core crash consistency | S09-05,Recovery prior | CORE-03,REC-01 | T-DB,T-REC | G1/G6 |
| REQ-034 | Controlled updates, verified migrations, no silent rollback data loss | S04-08,S09-04 | CORE-03,REL-01 | T-DB,T-REC | G1/G6 |
| REQ-035 | Layered tests, deterministic fault injection, health, targeted fuzzing | S09-01,S09-02,S09-03,S09-07 | CORE-08,LLM-01,QA-01,QA-03 | T-WORKER,T-WIRE,T-REC | G2/G6 |
| REQ-036 | Scope-based gates/evidence regression/no false PASS | S09-09,S09-10,S10-06,S10-07 | PREP-04,QA-01,QA-03 | T-CI,T-PERF | G0–G6 |
| REQ-037 | Three-level scope, vertical slices and aggregate gates | S05-10,S06-06,S06-07,S10-01 | PREP-01,PREP-05,QA-01,QA-02,G4-CLOSE,QA-03 | T-ARCH,T-CHAT,T-CROSS | G0–G6 |
| REQ-038 | Just-in-time tech, controlled experiments, approved evolution | S06-09,S10-09,S10-10,S11-10 | PREP-04,RES-01 | T-ARCH | G0+ |
| REQ-039 | Dedicated PM, domain ownership, contract task cards and DAG | S10-02,S10-03,S10-05,S11-01 | PREP-04 | T-CI | G0 |
| REQ-040 | Isolated worktrees, controlled PR, protected main/delegated review | S10-04,S11-08 | PREP-04 | T-CI | G0 |
| REQ-041 | Engineering knowledge base, Projects+Issues+registry, MTS+domain specs | S10-08,S11-02,S11-06 | PREP-01,PREP-04 | T-CI | G0 |
| REQ-042 | Windows hardware compatible, owner hardware/hybrid CI/trusted local tests | S11-03,S11-04 | CORE-06,PLAT-01,QA-01 | T-UI,T-CI | G3 |
| REQ-043 | Incremental releases with explicit scope manifest and applicable gates | S11-09 | PREP-05,QA-01,QA-03 | T-CI,T-REL | Release |
| REQ-044 | Provider Manager and Universal LLM Router: profiles, credentials, capability/resource/policy filtering, manual route, no silent cloud or paid fallback | LLM domain prior,S06-03 | DOM-01 | T-OP,T-DOM | G4+ |
| REQ-045 | Prompt Manager and Usage & Quota: versioned prompts, actual usage/cost provenance, limits and unknown outcomes | LLM domain prior | DOM-02 | T-DOM,T-DB | G4+ |
| REQ-046 | Full Visual roadmap: separate epics and acceptance for all Studio/settings/audit functions | Design Issue #2 CC/SI,Visual Architecture | VIS-FULL | T-UI | G6/selected release |
| REQ-047 | Bounded aggregate buffers, explicit unsaved status and backpressure, no user generate before durable prompt/context | S06-05,S07-07,S07-09 | CHAT-06,CHAT-05,CHAT-01 | T-STREAM,T-DB,T-CHAT | G3 |
| REQ-048 | Render budget/telemetry subscriptions/settings patch/apply/revert revision semantics | S08-09,S11-07,Design SI | PREP-03,VIS-INT-01,VIS-REND | T-OP,T-UI | G0/G3/G5 |

## Crosswalk обязательных правил (проект группировки, не новый нормативный реестр)
Канонические принципы: [Core architecture](core/ARCHITECTURE.md), [Visual Auditor](visual/AUDITOR.md). Точные ранее названные правила должны быть сверены владельцами доменов; не придумывать отдельные ID/тексты без источника. Следующие группы задают конкретные проверяемые условия и связи. До G0 принять применимые к First Console правила поштучно; полный DPS/REC/Visual crosswalk уточнить до соответствующего scope.
| Семейство | Обязательное условие | Владелец | Проверка |
|---|---|---|---|
| CORE architecture | Rust, independent UI, no mandatory model, no cycles, one owner, typed, lazy, bounded, no blocking UI, owned tasks/cache cleanup, domain state, justified unsafe and versioned contracts | Core | T-ARCH/T-WIRE/T-RES |
| CORE execution | immutable snapshots, direct calls, events not truth, no text loss due UI, resource reserve, no false evidence, vertical slice/minimal crates | Core | T-OP/T-STREAM/T-CHAT/T-RES |
| SEC trust/policy | deny default, least privilege, typed caller/scope/confirmation, no LLM authority, no silent cloud, no insecure fallback, secret vault and no secret logs, bounded brokers, restore not bypass | Security | T-OP/T-ISO/T-SUPPLY |
| ISO | AppContainer/Job/ACL/handle boundary, verified launch, stable profiles/minimal grants, no global loopback, reparse/TOCTOU, fail closed, GPU/network native evidence | Security | T-ISO/T-MODEL/T-WORKER |
| DPS | signed production, dev verified isolation/no prod data, versioned manifest/trust, explicit grants, staged/LKG, no silent expansion | Core/Security | T-PLUGIN/T-SUPPLY |
| REC | independent launcher, durable journal, verified backup/restore, idempotent retry, preserve newer data, no blanket recovery bypass | Recovery | T-REC/T-DB |
| Visual GEO/TXT/UI/LAY/SKN | Protected core rules, independent Rule Validator, no unsafe .drmskin, reference comparison, keyboard/contrast/DPI, no hidden quality degradation | Visual | T-UI/T-OP |
Exact test case IDs, conditions, execution commands and evidence links required in accepted task cards; family membership is not functional coverage. All runtime evidence NOT RUN. S06-10 remains historical OPEN.

[Individual rule verification checklist](quality/RULES.md) expands the grouped crosswalk into proposed individually testable clauses without fabricating historical IDs. [Joint review and handoff](product/G0_HANDOFF.md) records independent acceptance requirements.