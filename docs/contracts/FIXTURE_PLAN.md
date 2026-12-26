# Golden contract fixture plan — предлагается

[Contracts](CONTRACTS.md) · [Requirements](../REQUIREMENTS.md) · [Tasks](../product/TASKS.md) · [Acceptance](../quality/ACCEPTANCE.md).

32 стабильных case IDs, семантические сценарии и ожидаемые assertions. **NOT RUN**; это пока не исполняемые Rust/TS-тесты. Точные DTO/error codes, canonical fingerprint encoding и generator выбраны в CORE-02; wire bytes — в LLM-01; durable storage — в CORE-03. Cases используют synthetic identities/data, controlled clock и детерминированный event ordering; concurrent cases также требуют реальных stress tests. Ни одна fixture не заменяет native Windows/GPU/inference evidence.

| Case | Семейство | Задача | Требование | Сценарий | Ожидание |
|---|---|---|---|---|---|
| FX-OP-01 | T-OP | CORE-02 | REQ-003 | Один authorized caller, одинаковые operationId и fingerprint дважды | Одно acceptance и не более одного effect; repeat возвращает записанный status |
| FX-OP-02 | T-OP | CORE-02 | REQ-003 | Одинаковый operationId, другой payload | Conflict; original effect не изменён |
| FX-OP-03 | T-OP | CORE-05 | REQ-030 | Caller B запрашивает/confirms/cancels operation A без grant | Deny без раскрытия приватных operation details A |
| FX-OP-04 | T-OP | CORE-05 | REQ-030 | Deny, expire или cancel confirmation | Нет effect; replay не может authorize |
| FX-OP-05 | T-OP | CORE-05 | REQ-030 | Policy/state revision меняется до confirmation | Stale challenge отклонён; нужна новая submission |
| FX-OP-06 | T-OP | CORE-02 | REQ-003 | Concurrent duplicate submission и confirmation | Не более одного durable acceptance и effect |
| FX-OP-07 | T-OP | CORE-02 | REQ-003 | Unknown version/command, missing field, direct mutation bypass | Типизированный reject; нет effect или unguarded path |
| FX-OP-08 | T-OP | CHAT-06 | REQ-047 | Cancel конкурирует с completion | Единственный terminal outcome; accepted cancellation не является stop proof |
| FX-OP-09 | T-DB | CORE-03 | REQ-010 | Crash после local durable mutation до reply | Записанный result восстановлен; effect один раз в covered transaction |
| FX-OP-10 | T-DOM | DOM-02 | REQ-045 | Потерян внешний paid response | `outcome_unknown`; automatic retry отсутствует |
| FX-ST-01 | T-STREAM | CHAT-01 | REQ-009 | Deltas 1,2,2,3; duplicate 2 | Text 1+2+3 ровно один раз |
| FX-ST-02 | T-STREAM | CHAT-01 | REQ-009 | Delta 3 при отсутствующей 2 | Нет blind append; replay/snapshot |
| FX-ST-03 | T-STREAM | CHAT-01 | REQ-009 | Reconnect после ring eviction while generation continues | Atomic snapshot barrier, затем ordered deltas |
| FX-ST-04 | T-STREAM | CHAT-01 | REQ-009 | Old epoch event после нового authoritative snapshot | Old epoch игнорируется |
| FX-ST-05 | T-STREAM | CHAT-01 | REQ-009 | Sequences 9007199254740992, затем 9007199254740993 | Точный uint64 ordering, без потери precision JS Number |
| FX-ST-06 | T-STREAM | CHAT-01 | REQ-009 | Потеряно terminal notification | Status/snapshot возвращает authoritative terminal result |
| FX-ST-07 | T-STREAM | CHAT-05 | REQ-047 | Slow UI/storage, queue cap, disk full | Bounded backpressure или stop; unsaved/partial видимы |
| FX-ST-08 | T-DB | CHAT-05 | REQ-010 | Crash после `persistedThroughSeq=2`, `displayed=3` | Восстановлены durable 1..2; tail может быть потерян, interrupted |
| FX-ST-09 | T-CHAT | CHAT-06 | REQ-047 | Отсутствует durable prompt, invalid context или reservation denied | Reject до execution; обхода G2 user нет |
| FX-ST-10 | T-CHAT | CHAT-04 | REQ-013 | Profile изменён during active generation | Active snapshot не изменён |
| FX-CAP-01 | T-CROSS | LLM-02 | REQ-004 | Capability unknown/unsupported | Причина видима; fake capability отсутствует |
| FX-MET-01 | T-UI | VIS-INT-01 | REQ-048 | GPU metric unavailable/stale; unsubscribe | Не zero; показана freshness; resource released |
| FX-MET-02 | T-UI | VIS-REND | REQ-048 | Давление render budget during inference | Только advisory; нет unauthorized inference/visible changes |
| FX-CFG-01 | T-OP | CORE-02 | REQ-048 | Apply r1 draft после committed r2 | Revision conflict; overwrite отсутствует |
| FX-CFG-02 | T-OP | CORE-05 | REQ-030 | Visual/Evolution пытается изменить protected setting | Denied; policy ослабить нельзя |
| FX-CFG-03 | T-UI | VIS-BASE | REQ-027 | Invalid `.drmskin`/incompatible rollback | Draft error; active LKG сохранён |
| FX-WIR-01 | T-WIRE | LLM-01 | REQ-008 | Oversize/truncated/malformed UTF8/unsupported version | Ограниченный rejection до allocation |
| FX-WIR-02 | T-WIRE | LLM-01 | REQ-008 | Data flood while cancel pending | Ограниченный control priority |
| FX-ISO-01 | T-SUPPLY | TRUST-01 | REQ-006 | Unverified executable/effective dependency | Нет execution, включая isolation probe |
| FX-ISO-02 | T-ISO | SEC-01 | REQ-031 | Required policy unsupported или token/job proof fails | Fail closed; downgrade отсутствует |
| FX-ISO-03 | T-MODEL | LLM-03 | REQ-015 | Reparse/replace/reopen model после verification | Reject или reverify фактической opened identity |
| FX-RES-01 | T-RES | CORE-07 | REQ-019 | Concurrent admissions превышают logical budget | Не более allowed reservation, release один раз |

## Обязательные metadata fixture

`caseId`, `semanticContractVersion`, `initialState`, ordered actions, expected authoritative state/effects/errors, test environment, actual evidence. Generated TS и Rust fixtures проверяются против одного контракта; точная enum/field compatibility и serialization фиксируются до dependent code. Sequence strings — канонический uint64 decimal, без leading zeros кроме zero; overflow отклоняется. Golden changes проходят review; secrets/real paths отсутствуют. Runtime assertions, commands, test logs и independent sign-off записываются в связанных Issues/PR.

## Приложение с execution evidence — 2026-12-21 (branch `vibe/contract-fixtures-b13ef1`)

Append-only запись о том, какие golden cases теперь имеют исполняемые evidence. Cases, не listed здесь, остаются **NOT RUN** по причинам из plan (native Windows/GPU, storage engine, CHAT-01 replay authorization, real inference). Commands и results воспроизводимы из branch; CI повторяет их на каждом PR.

### Реализовано как Rust tests — `crates/drm-contracts/src/fixtures.rs` (`cfg(test)`)

Command: `cargo +1.85.0 test -p drm-contracts --locked` → 10 passed / 0 failed (включая pre-existing sequence test).

| Case | Тест | Результат | Примечание к области |
|---|---|---|---|
| FX-ST-01 | `fx_st_01_duplicate_delta_classified_not_appended` | PASS | Уровень classification; text-exactly-once относится к UI/storage |
| FX-ST-02 | `fx_st_02_gap_requires_resync_not_blind_append` | PASS | Gap не продвигает watermark |
| FX-ST-04 | `fx_st_04_epoch_change_forces_resync_reset` | PASS (partial) | Только epoch reset; stale-epoch ignore после authoritative snapshot = CHAT-01, **NOT RUN** |
| FX-ST-05 | `fx_st_05_uint64_boundaries_exact_beyond_js_number` | PASS | 2^53/2^53+1 exact, canonical form, overflow reject, `u64::MAX` |
| FX-ST-06 | `fx_st_06_terminal_state_locks_stream` | PASS (partial) | Только terminal lock; status/snapshot query после lost notification = storage, **NOT RUN** |
| FX-OP-07 | `fx_op_07_unknown_contract_version_rejected` | PASS (partial) | Половина version; unknown command discriminant покрыт TS fixture ниже |
| — | `fx_snapshot_watermarks_persisted_never_exceeds_through` | PASS | Snapshot invariant `persistedThroughSeq <= throughSeq` |
| — | `fx_op_state_machine_rejects_invalid_transitions` | PASS | OperationState transition graph, terminal immutability |
| — | `fx_sequence_zero_is_watermark_not_delta` | PASS | Zero watermark валиден, zero delta отклоняется |

### Реализовано как TypeScript wire fixtures — `packages/contracts/compatibility.fixture.ts`

Command: `npx -y -p typescript@5.8.3 tsc --strict --noEmit --moduleResolution Bundler --module ESNext --target ES2022 packages/contracts/compatibility.fixture.ts` → PASS (exit 0; каждый `@ts-expect-error` проверен как фактическая ошибка).

- FX-OP-07 command half: `@ts-expect-error` на `system.exec` (pre-existing).
- FX-ST-05 TS half: `@ts-expect-error` на numeric `seq` (pre-existing) плюс новые adapter DTO fixtures: StatusResult, GpuInfo, HardwarePassport, HistoryRecord, HistoryPage с negative tests (numeric `persistedSeq`, arbitrary state string, unknown field) — все `@ts-expect-error` проверены.

### Extended joint acceptance — `apps/desktop/tests/adapter-joint/`

Command: `node apps/desktop/tests/adapter-joint/run.mjs` → `JOINT_ACCEPTANCE_PASS`, 22 checks (было 7).

- Synthetic history расширена до 45 records (единый source: `fixtureRecords`, export из `packages/visual/adapter-fixture.ts`, import в host mock), поэтому host fixed-page-20 pagination теперь exercised end-to-end.
- Новые evidence: три host pages с absolute cursors fixture-20 → fixture-40 → null (tail из 5) на **обеих** implementations; client-side truncation limit=7 с recomputed cursor fixture-7 и continuation; invalid limits 0 / 21 / 2.5; first и last records `readGeneration`.
- Известный документированный gap не изменился: domain-error code parity на Tauri path (host `Result<T,String>` wire) — tracked в #242, printed как INFO, не asserted.
