# Межветочные контракты — границы интеграции

**Статус:** проект нормативного соглашения в drmOwnership Draft; архитектурные требования ниже — **инварианты**, а не уже существующие Rust/TypeScript types и не разрешение на production launch. Основание: актуальные на 2026-12-12 diff PR #133, #153, #154, #157, #158, #160 и [Ownership](COMPONENT_OWNERSHIP.md).

## Обязательное согласование изменений

Перед изменением каждого протокольного API/ABI, доверительной границы, durable terminal, процесса либо CI gate: назвать владельца, base/head SHA, потребителей, ожидаемые pre/postconditions, negative and positive controls, компиляционные цели, rollback и affected PR. Смена interface только после решения владельца компонента и согласования зависимых интеграторов. Не использовать зелёный CI другого SHA как evidence своей ветки.

| ID | Граница | Обязательные preconditions | Обязательные postconditions / запрещённая подмена доказательств | Текущая проверка |
|---|---|---|---|---|
| XBR-01 | **Trusted launch** (#160 producer → #154/#158 consumer) | Независимо подтверждённые release/manifest, DLL+EXE bytes/identity, строгий path и ACL snapshot, отсутствие TOCTOU, подтверждённый protected OS containment и scoped permit | Единственный допущенный process/scope с удостоверенной image identity; `HelloAck` никогда не заменяет binary trust; без доказательства — Unsupported/deny | **BLOCKED** production |
| XBR-02 | **Admission** (#133/#154/#160 → #158) | Authorization/session/epoch, свободная измеренная и ограниченная квота, verified scope и лимиты; ревизии immutable | Резервация держится до подтверждённого scope exit/terminal; ошибка не приводит к фальшивому Loaded/Cancelled | **UNASSIGNED / BLOCKED** |
| XBR-03 | **Worker ownership** (#153 producer; #133 conflict → #154/#158) | Однозначный owned scope handle; нельзя attach by PID и нельзя заменить Job scope root-process status | Cancel intent ≠ kill ≠ exited; recovery сохраняет владение/reservation при неизвестном exit; один reaper; shutdown не оставляет ложный SUCCESS | **PARTIAL**, две несовместимые recovery-реализации |
| XBR-04 | **DRMF v2/session** (#153 → #154/#158) | Verified handshake/version/build/capability, one generation identity, bounded control/text channels, explicit backpressure | Generation watermark monotonic, no text before authorization, for dispatched generations, `Generate` precedes matching `Cancel` on wire; pre-dispatch revocation is a separate host outcome, no hidden drop of result; fail-closed invalid frame | **PARTIAL**, merge order pending |
| XBR-05 | **Cancellation** (#158 orchestration → #153 protocol) | `generation_id` + `session_id` + `stream_epoch` match live admitted generation; authenticated worker | Requested/AlreadyStopping ≠ Cancelled; authenticated Completed remains valid if consistent with the final barrier and protocol state, cancelled persisted only from authenticated terminal after drains | **DENY-DEFAULT**, positive E2E not run |
| XBR-06 | **Drain → durable terminal** (#153/#154 → #158/#133 storage) | Worker scope exit, independent control/text EOF, joined reader threads and writer result, all prior text/durable checkpoints resolved | Exactly one terminal SQLite commit after full barrier; no stale epoch, no synthetic success on reader error, storage ambiguity seals state | **BLOCKED** end-to-end |
| XBR-07 | **UI/Tauri** (#154 shell; #158 Stop) | Typed request/response, no hidden capability bypass, current generation/epoch | Stop disabled or Unsupported before admitted generation; real Stop state only after producer evidence; reconnect uses durable prefix | **PARTIAL**, only negative WebView evidence |
| XBR-08 | **CI evidence and provenance** (#157 → all) | Fixed source HEAD/build/test environment; all applicable gates, no stale cached PASS | CI acceptance only measured at same SHA and configuration; no gate weakening, budget metrics measured not asserted | **PARTIAL**, individual workflows ≠ G3 |
 
## Live disagreement ledger (must be resolved before combined integration)

- **OWN-01 / P0 reaper vs session recovery:** #133 asynchronous `drm-worker-reaper` vs #153/#158 `drm-scope-recovery`. Select one ownership-lifetime strategy; demonstrate process-tree scope exit and quarantine behavior. Temporary direct `Child` cannot be rebranded production sandbox.
- **OWN-02 / Protocol cancellation order:** #133 `take_ready_cancel(pending, generated)` requires Generate flushed before Cancel; other writer variants can use pending priority. Four source variants: #133 gates priority on flushed Generate; #153 uses pending.swap before queue receive; #154 revokes readiness and skips matching queued Generate while sending priority Cancel; #158 uses one bounded FIFO and reports enqueue failure. Test pre-dispatch revocation separately from in-flight cancellation; never send an orphan Cancel or claim a worker terminal for an undispatched generation. Preserve late writer failures and test saturation.
- **OWN-03 / Terminal barrier:** #153 `Coordinator` and #154 implementation join transport; #158 durable chat may commit a terminal from watermark without receipt of joined threads. One explicit barrier must guard SQLite terminal.
- **OWN-04 / Trust ownership:** #158 `LockedExecutable` and #160 staged ACL transaction/FileIdInfo are orthogonal checks but can produce different allow/deny decisions; no double launcher and no implied acceptance.
- **OWN-06 / Interface ownership:** #133/#154 admission and #158 deny-default generate/cancel have incompatible readiness assumptions. No production user generation until signed-off integration acceptance.

- **OWN-05 / Tauri integration:** reconcile main.rs/build.rs across #133/#154/#157/#158; preserve capability boundaries and CI provenance.

## Transition protocol

1. Владелец компонента публикует контракт и тесты на своём PR, указывает exact SHA и изменения поведения; потребители обновляют только свои adapters.
2. PR интеграции собирает changes в порядке зависимостей: foundational P0 + approved protocol/worker → native security proof → admitted generation/cancellation/durable barrier → Tauri native E2E. PR #157 CI-regulations применяются независимо, без ослабления required gates.
3. Если любой security/blocker не решён, оставить Draft и deny-default. Не считать порядок интеграции разрешением на merge.
4. Открытые вопросы назначаются Product Owner/PM, на каждом checkpoint обновляется [реестр](ACTIVE_WORKSTREAMS.json) только после проверки GitHub, с историей решений.
 
## Minimum contract acceptance matrix

| Test family | Positive control | Negative/fault control | Evidence |
|---|---|---|---|
| TRUST-01, T-SUPPLY | Real owner and inherited DACL, pinned DLL + image identity, actual contained launch | Reparse/mutation, counterfeit SHA, untrusted ACL, wrong image | Windows job, raw log and tested SHA |
| SEC-01, T-ISO | Job-wide exit and approved scoped access | Denied writes/process/network, failed cleanup/ACL rollback | Disposable Windows host + independent acceptance |
| LLM-01, T-WIRE | Handshake → Generate → stream → terminal/EOF → joins | Cancel-before-Generate, corrupted frame, delayed writer error | Protocol/transport tests and binary trace |
| CHAT-06, T-DB | Durable prefix, joined transport, committed terminal, reconnect | Slow/full SQLite, crash, late EOF, wrong epoch | SQLite receipts, exact worker lifecycle, UI native evidence |
| T-CI | Code+format+tests on candidate | wrong SHA, stale artifacts, malformed evidence | per run/attempt/job, no fabricated PASS |

Current document package is policy/docs-only. Positive acceptance for these cases is **NOT RUN** under this PR.
