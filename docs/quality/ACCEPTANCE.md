# Приёмка и доказательства — MTS 0.2

Приёмка gate остаётся отдельной от индивидуальных результатов тестов. [Tasks](../product/TASKS.md) · [Requirements](../REQUIREMENTS.md) · [G0](G0_REVIEW.md).

| Gate | Обязательный результат |
|---|---|
| G0 | Принятый MTS/индекс решений, именованные роли, совместные контракты, применимый rule crosswalk, DAG и план evidence/permission; closure record |
| G1 | Фактический Core bootstrap/storage/policy/resources/fitness, без model boot, contract compile/generation |
| G2 | Проверенный binary и применимая изоляция перед execution; fixed reference model native smoke/load/cancel/unload, baseline evidence; без user API |
| G3 | CHAT-06 ready, фактический Tauri user chat, durable prompt/context/snapshot/history, reconnect/cancel/fault tests, native baseline и UI responsiveness |
| G4 | G3 + все declared G4 requirements включая model discovery/catalog/download, verified packages и QA-02 cross-engine (G4-CLOSE), без unsupported claims |
| G5 | G4 + measured profiles/quality regression, simulator calibration, approved optimization; renderer evidence если заявлен |
| G6 | Все required full-platform scope tasks, independent security/recovery, migrations и release acceptance |

Каждый gate требует все применимые mandatory REQ/test cases, предыдущие применимые gates, отсутствие critical safety blocker, документированный scope и принятие владельцем. Test family не является gate. Для partial 0.x scope зафиксируйте конкретное применимое подмножество без заявления полного позднего gate.

Для закрытия Lightweight и Standard задач используйте только применимые scoped checks и не заявляйте закрытие G0–G6. Полный gate/evidence packet остаётся обязательным для Strict release и security изменений; critical security независимо блокирует независимо от метки задачи.

## Тестовые семьи

| ID | Cases / stages |
|---|---|
| T-ARCH | G0 doc/contract review; G1 фактический compile/dependency fitness, без mandatory model, owner boundaries |
| T-OP | Policy/confirmation challenge, replay/revision/expiry/duplicate, typed errors, cancellation race, settings validation |
| T-WORKER | Фактический owned worker lifecycle, OOM, hanging/cancel/cleanup, health, без foreign process kill |
| T-WIRE | Handshake, bad lengths/UTF8, malformed/truncated/duplicate frame, bounded control priority, fuzz |
| T-STREAM | UI slow/reconnect/snapshot barrier/epoch, duplicate/gap/terminal, aggregate bounds и slow storage |
| T-DB | Durable prompt/atomic effects, watermarks, migrations, crash, disk-full, restore |
| T-CHAT | G2 fixed engineering smoke; G3 user path context/profile/tokenizer/template/history/cancel |
| T-MODEL | Фактическая opened artifact identity, reparse/replacement/mutation, malformed metadata, без auto mutation, download resume |
| T-RES | Atomic reservation/races/OOM, observed vs estimated vs enforced, release |
| T-PERF | Pinned paired native/UI baselines, TTFT/pre/decode, CPU/GPU/RAM/VRAM, quality regression |
| T-UI | Native Tauri/WebView2, screenshots vs approved baseline, input/frame latency, keyboard/accessibility, studio scopes |
| T-ISO | Verified backend token/job/ACL/handles, deny file/network/process, positive access, GPU, без downgrade |
| T-SUPPLY | Точный executable/dependency provenance, signature/manifest/hash, staging, revocation freshness |
| T-CROSS | Применимый engine capability parity и independent real baselines |
| T-PLUGIN | DPS package trust, permissions, unsigned dev fail closed, lifecycle и rollback |
| T-REC | Independent recovery, реальный restore в отдельном расположении, corrupted backup, journal и migration faults |
| T-CI | DAG/traceability, scope gates, required checks, independent reviewer, без false PASS |
| T-DOM | Provider routing/policy/vault, prompt revisions, usage/quota, unknown cost/outcome |
| T-REL | Install/launch/update/uninstall per advertised scope, migration/backup/rollback, verified artifact и OS matrix |

## Reference suite и измерения

Owner hardware passport (CPU exact model/flags/topology, RAM, GPU/driver/VRAM, PCIe, disk/OS/WebView2). REF-BASE перед G2: small verified artifact, license/revision/hash/tokenizer/chat template/fixed prompt/profile, expected capability, native executable и isolation. LLM-05 записывает paired native baseline перед G3. OPT-01 позже расширяет small/medium/large Dense/MoE/long-context sets, использовать существующие модели где возможно. Version manifests, никогда не переписывать исторические результаты при замене модели.

Перед измерением зафиксировать workload и comparability: model/build/backend/context/seed/samplers/token/template, cache cold/warm, warm-up, sample size/repetitions, thermal/power/other load, process boundary, observation window и CPU normalization (total system capacity vs per-core), RAM working set/private/commit и shared pages distinction, VRAM metric source, timing clock. Отчёт median и p50/p95/p99 где достаточно samples, sample count, spread и raw data, outliers с причинами, confidence/tolerance выбранные до результатов; без cherry-picking. TTFT end-to-end vs engine first token отдельно; prefill/decode, load/unload, errors, frame и input latency, disk IO, peak/steady memory; сравнивать native same workload, same output-quality constraints. Quant/Cache/speculation comparisons отдельно проверяют quality, не только speed. Нет universal deterministic output claim.

Предлагаемые target budgets, НЕ измеренные или принятые release thresholds: Core idle ≤30 MiB; full app incl WebView idle ≤150 MiB; idle CPU ≤0.5% (требуется definition); cold start ≤1s, warm ≤500ms; IPC p95≤5ms short command; 60 FPS active interaction (idle не continuously render); inference overhead ≤2% против сопоставимого native. Валидировать feasibility и согласовать thresholds перед превращением в gates.

## Release Scope Manifest (каждый 0.x и v1.0)

Fields: proposed release ID, commit/build hash, signed/verified artifact inventory и dependency manifest/SBOM, advertised supported OS/driver/hardware matrix, included/excluded capabilities, REQ/task/case IDs, mandatory gate subset, security risk dispositions, license/known limitations, installation/launch/uninstallation tests, update/migration/backup/restore/rollback as applicable, compatibility и user data preservation, independent reviewer evidence, Owner release decision. Early release need not include full DPS/drmRecovery, но minimum data consistency, trust/installation и applicable safety никогда не waived. Unavailable mandatory evidence блокирует release; удалить scope с явным owner decision, не false PASS.

## Local runner

Первые runs manual или verified pinned test package под limited account; verify exact source/build, test workspace/cleanup, без prod secrets, limited network, explicit consent, без arbitrary PR. Перед runner automation: security review of credentials, event trust, workflow pinning, permission scopes, isolation/network и teardown. Нет persistent public PR runner на ПК владельца по умолчанию. CI scope-based плюс required global checks; нельзя skip applicable dependent tests.

## Evidence

PASS только фактическая проверка, FAIL, NOT RUN, UNAVAILABLE, PARTIAL, NOT APPLICABLE с причиной; STALE freshness distinct. Каждый case लिंकует commit/artefact, test version, environment, commands, raw logs, expected threshold, result и reviewer. Critical security независимо блокирует. Deterministic fault injection только в temporary data, без production hooks; тестировать slow UI/storage, disk full, IPC/cancel races, process crash, OOM, driver failure, invalid signatures/ACL, migration и restore. Полная native Windows user-chat, GPU/AppContainer/MXC/renderer/quality acceptance остаётся неподтверждённой.

## Engineering review integration evidence (2026-12-09)

PRs #22, #21, #23, #14, #20 и #24 merged. Индивидуальные candidate checks: [Core #20](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368323526), [Windows Desktop #20](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368323422), [Web Lite #22](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368315031). Workspace tests, runtime smoke, native integration tests и executable self-check прошли на соответствующих candidate revisions. Это PARTIAL evidence, не G3 closure или proof комбинированного final-main run. Фактический Tauri user chat, native baseline, responsiveness и оставшиеся mandatory cases требуют отдельного evidence и принятия владельцем. Сохранить v1 database backup перед migration когда требуется rollback к v1 binary.
