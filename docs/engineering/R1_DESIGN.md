# R1 Protected Launch — проект для owner review

| Поле | Значение |
|---|---|
| Статус | **PROPOSED / OWNER REVIEW REQUIRED** |
| Base | `9d826b1137828a684399461f00f630ec93e52919` |
| Issue | [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) — остаётся открытым |
| Текущий product scope | Local-only Portable; **R1 NOT APPLICABLE** по [решению владельца](https://github.com/dreamkinRU/drmLLMstudio/issues/159#issuecomment-8087050614) |
| Implementation | **NOT AUTHORIZED / NO CODE IN THIS CHANGE** |
| Runtime acceptance | **NOT RUN** |
| Release decision | **NOT REQUESTED / NOT GRANTED** |

> Этот документ не расширяет текущий scope, не реактивирует R1, не разрешает implementation, merge или release и не меняет local CPU Portable path. Он описывает возможную архитектуру только для будущего beyond-local-only scope — например, marketplace моделей, multi-user или execution untrusted code — после нового явного решения владельца.

## 1. Цель и non-goals

Цель — определить единую fail-closed цепочку:

```text
authenticated release
  → verified exclusive staging
  → one-use LaunchPermit
  → exact SID / minimal ACL transaction
  → suspended AppContainer + owned Job
  → protected DRMF worker and real GGUF
  → Job-wide exit
  → exact ACL restoration and independent readback
  → evidence or quarantine
```

Non-goals:

- изменить текущий local-only Portable или local resident inference;
- выдать Tauri IPC, renderer или caller-supplied digest право создавать permit;
- разрешить произвольные пути модели, аргументы worker, команды или network listeners;
- добавить broad parent/system ACL grants, глобальный loopback или silent fallback в неизолированный процесс;
- считать trusted host, Job, SHA-256, успешный `HelloAck` или synthetic fixture самодостаточным proof sandbox/trust;
- закрыть #159, SEC-01, TRUST-01, CHAT-06 или release gate этим документом.

## 2. Traceability

Связь с [реестром требований](../REQUIREMENTS.md) является **PROPOSED**, пока владелец не реактивирует scope:

| Требование | Применение в этом design | Tasks / gates |
|---|---|---|
| REQ-006 | Verified engine packages, binary trust до execution, staged activation | TRUST-01, ENG-03 / T-SUPPLY |
| REQ-007 | Owned worker lifecycle, graceful cancel и owned escalation | CORE-08, LLM-04, LLM-05 / T-WORKER |
| REQ-008 | Bounded typed control/data protocol | LLM-01 / T-WIRE |
| REQ-015 | Bounded readers, progressive verification, фактическая file identity | LLM-03, MOD-01 / T-MODEL, T-ISO |
| REQ-030 | Policy, brokers и least privilege без silent authority | CORE-05, PLAT-01 / T-OP, T-ISO |
| REQ-031 | Verified sandboxrs/default, MXC alternate, fail closed | SEC-01, SEC-02, TRUST-01 / Before untrusted/G6 |
| REQ-033 | Independent recovery и фактическая restore verification | CORE-03, REC-01 / T-DB, T-REC |
| REQ-035 | Deterministic fault injection, health и targeted fuzzing | CORE-08, LLM-01, QA-01, QA-03 |
| REQ-036 | Scope-based evidence без false PASS | PREP-04, QA-01, QA-03 |
| REQ-042 | Windows/hardware compatible evidence на owner equipment | CORE-06, PLAT-01, QA-01 |

Статусы имеют разные смыслы: `PASS` — выполненная проверка на exact SHA; `PARTIAL` — покрыта только часть gate; `NOT RUN` — проверка не выполнялась; `UNAVAILABLE` — среда недоступна; `NOT APPLICABLE` — gate исключён утверждённым scope; `skipped` никогда не является `PASS`.

## 3. Фактическое состояние на Base

Это source inspection, а не новый runtime PASS.

| Компонент | Что уже присутствует в исходниках | Граница / не доказано |
|---|---|---|
| [`apps/desktop/launch-trust/src/lib.rs`](../../apps/desktop/launch-trust/src/lib.rs) | Compiled `DRM_TRUSTED_POLICY_SHA256` и `DRM_TRUSTED_SOURCE_COMMIT`; strict policy/manifest schema; approved/revoked manifests; expiry и revocation freshness; SBOM digest; fixed worker/model names; bounded DLL inventory. Windows issuer проверяет все sources до mutation, создаёт exclusively new root, копирует через `create_new` + `flush` + `sync_all`, закрепляет ancestors/components, проверяет final path, Volume Serial Number, 128-bit File ID, reparse, object type, hardlinks и delete-pending. `LaunchPermit::consume(self)` даёт type-state transition, `recheck_before_launch()` повторяет expiry/identity/hash checks. | Это issuance/pinning primitive, **не AppContainer, не ACL grant и не subprocess launcher**. Удаление `ProtectedSession` явно не является OS security teardown. Интегрированный runtime issuer на текущем Base — **NOT RUN**. |
| [`apps/desktop/src-tauri/src/main.rs`](../../apps/desktop/src-tauri/src/main.rs) | `prepare_protected_release` вызывает `issue(...).map(|permit| permit.consume())`. | Windows-only, `#[allow(dead_code)]` diagnostic wiring; нет Tauri command, выдающего или принимающего permit; нет связи с production launch. |
| [`drm-stdio-protected-worker.rs`](../../tools/llama-native/src/bin/drm-stdio-protected-worker.rs) и [`serve_protected_staged_cpu`](../../tools/llama-native/src/lib.rs) | Candidate worker не принимает arguments/user model path; использует staged `ro/model.gguf` и `rw` cwd; CPU profile; DRMF Text/Control; cooperative cancel и terminal ordering. | Source прямо требует, чтобы caller самостоятельно установил release trust, AppContainer/Job и ACL rollback. Реальный protected GGUF load/generate/cancel/unload — **NOT RUN**. |
| [`tools/sandbox-compat/src/lib.rs`](../../tools/sandbox-compat/src/lib.rs) | Compile-only API compatibility probe для sandboxrs AppContainer, `env_clear`, resource limits и `try_wait_scope`. | Deliberately no launch/executable; type-check не доказывает isolation. |
| [`native_release_boundary.rs`](../../tools/sandbox-compat/native_release_boundary.rs) | Отдельный ownership sketch `VerifiedRelease → VerifiedStaging → LaunchPermit → ProtectedSession`. | Нет public/trusted constructor; типы intentionally не связаны с `launch_verified`; нельзя считать working permit. |
| [`production_launcher.rs`](../../tools/sandbox-compat/production_launcher.rs) | Candidate проверяет worker/model SHA-256, строит AppContainer state, запускает worker, выполняет DRMF exchange и Job-wide cleanup. | `pub(crate)`/`#[allow(dead_code)]`, standalone candidate без authenticated permit, полного DLL inventory и интегрированного guaranteed ACL rollback; не production E2E. |
| [`native_acl_transaction.rs`](../../tools/sandbox-compat/native_acl_transaction.rs) | Candidate handle-based DACL snapshot, exact package SID checks, RO/RW inventory, alias/hardlink/reparse rejection, restore сохранённого descriptor и strict readback; unresolved restore ведёт к abort/quarantine. | Header прямо ограничивает candidate: нет native compilation/execution evidence для этого candidate; upstream grant path требует first-party Windows review. Capture сравнивает DACL bytes и указанную control mask, но не доказывает полный owner/group/SACL/inheritance lifecycle. |
| [`native_fixture.rs`](../../tools/sandbox-compat/native_fixture.rs) | CI-only fixed canary и reference scenarios, включая suspended pre-resume checks и Job-wide exit. | Fixture не является authenticated production release, arbitrary-model acceptance или реальным protected GGUF proof. |

Исторические [handoff](R1_AGENT_HANDOFF.md), [evidence ledger](R1_EVIDENCE_LEDGER.md) и [native acceptance plan](R1_NATIVE_ACCEPTANCE_PLAN.md) сохраняют реальные результаты старых SHA. Они не переносятся автоматически на Base. В частности, исторические fixture PASS для selected ACL targets не закрывают полный `production_stdio.acl_rollback`; исторический drift `0x0004 → 0x0404` (`SE_DACL_AUTO_INHERITED`) нельзя маскировать или normalize.

Текущий local Portable path прямо обозначает себя `local (not protected-release)`. Решение владельца **R1 NOT APPLICABLE для local-only Portable** остаётся authoritative и имеет приоритет над старыми статусами `BLOCKED` в исторических документах.

## 4. Security invariants

1. Никакой native execution до аутентификации exact release bytes и создания изолированного process scope.
2. Любая ошибка identity, policy, ACL, token, Job, DRMF или restore закрывает launch; silent fallback запрещён.
3. Permit создаётся только trusted host и потребляется один раз; type-state дополняется runtime one-use lease.
4. Staging root, ancestors, components и inventory остаются pinned до Job-wide exit и завершения restore.
5. Grants адресованы только точному AppContainer SID и только owned staging objects; никаких broad Everyone/ALL APPLICATION PACKAGES/system-parent grants.
6. Выход root process не равен выходу Job. ACL restore и profile deletion начинаются только после подтверждённой Job-wide quiescence.
7. Restore сравнивает исходные security descriptors, DACL bytes и control flags, включая `SE_DACL_AUTO_INHERITED`; несовпадение — FAIL/quarantine, не normalization.
8. При unresolved identity или restore нет автоматического удаления path: возможен карантин только для идентифицированного owned stage; foreign-path deletion запрещён.
9. Evidence привязан к exact source/artifact SHA, run/job/raw log, machine и independent reviewer; `skipped` и source-only checks не закрывают runtime gates.

## 5. Threat model

| Threat | Attack / failure | Required control | Minimum negative acceptance |
|---|---|---|---|
| Forged permit | Renderer/IPC или untrusted caller передаёт digests и получает launch | Host-only issuer, compiled trust anchors, no public constructor, type-state + one-use lease | IPC/caller digest, duplicate consume, unconfigured anchor → deny |
| Policy/manifest replay | Старый или revoked release повторно используется | Expiry, revocation freshness, approved/revoked sets, source/build binding; signature/key design — owner decision | Expired, future-dated, stale revocation, revoked manifest, wrong source commit → deny |
| Source substitution | Файл меняется между проверкой и копированием | Pin и hash всех sources до filesystem mutation; retained handles; post-copy rehash | Same-size tamper, rename, replace during copy → deny/quarantine |
| Stage path replacement | Path начинает указывать на другой object после pinning | Reopen by name, compare retained/reopened Volume+File ID, pin ancestors, inventory | Rename/relink/alias/case variation → deny; no foreign deletion |
| Hardlink/reparse/junction | Attacker вводит alias или redirect | `links == 1` для files, delete-pending/reparse/wrong-type rejection, recursive RW inventory | Internal/external hardlink, junction, symlink, delete-pending → deny |
| DLL hijack | Непроверенная dependent DLL загружается worker | Authenticated complete DLL/SBOM inventory, RO staging, no unreviewed fallback | Added/removed/changed/duplicate DLL → deny before resume |
| Excessive ACL / inheritance drift | Grant расширяет права или меняет control flags | Exact SID, minimal ACE, full baseline capture, transactional restore, independent SDDL/control readback | Partial grant, inherited ACE, `0x0004 → 0x0404`, wrong SID → FAIL/quarantine |
| Partial grant / crash | Сбой после части mutations оставляет смешанное состояние | Armed transaction, durable journal, restore всех known objects, recovery supervisor | Kill после каждого grant и во время restore; power-loss model отдельно |
| Token/Job escape | Child получает wrong token, capabilities или уходит из owned Job | Suspended launch; pre-resume TokenIsAppContainer, exact SID, zero capabilities, exact Job membership, handle/env allowlist | Wrong SID/capability/job/handle, child spawn, escape attempt → terminate scope |
| DRMF spoof/race | Fake ack, wrong generation/channel, replay, cancel vs terminal race | Strict v2 frames, host-side build/model binding, bounded independent channels, sequence/watermark и cancel linearization | Wrong build/generation/channel/length, duplicate/out-of-order, prefill/decode cancel |
| Malicious GGUF / OOM | Parser exploit или resource exhaustion до/во время load | Parse только внутри isolated worker; bounded metadata/reader; Job memory/process/time limits | Corrupt/truncated/oversized GGUF, OOM, timeout → bounded fail, host survives |
| Data exfiltration | Worker отправляет prompt/model/telemetry в network | Default-deny network, no inherited secrets/env, no global loopback; exceptions только explicit owner policy | Connect/listen/DNS/UNC attempt → deny и evidence без secrets |
| Unsafe teardown | Cleanup удаляет foreign/rebound path или live profile | Identity recheck, Job quiescence, exact restore, quarantine при uncertainty | Rebound stage, live child, failed readback → no delete/no profile removal |

## 6. Предлагаемые trust boundaries и компоненты

```text
Owner release authority                 Trusted Windows host
─────────────────────                  ─────────────────────────────────────────
signed/approved policy+manifest+SBOM → Release authenticator
                                          ↓
                                   Stage issuer / LaunchPermit
                                          ↓
                                   ProtectedSession + ACL transaction
                                          ↓
                                   Launch broker: suspended AppContainer+Job
                                          │
                                          ▼
Untrusted worker boundary          protected worker + fixed staged GGUF
                                          │ DRMF v2 inherited pipes
                                          ▼
Recovery/evidence boundary         Job reaper → ACL restore → readback
                                          ↓
                                   Closed evidence OR Quarantined
```

| Component | Current basis | PROPOSED responsibility |
|---|---|---|
| Release authority | Компилированные anchors и strict schemas в `launch-trust` | Owner-controlled policy/manifest/SBOM issuance, key custody, revocation и exact source/artifact binding |
| Stage issuer | Существующий Windows `issue` | Сохранить verify-before-mutation, exclusive staging, pinned handles и one-use capability |
| Launch broker | Разрозненные `production_launcher` и fixture spawn candidates | Единственный trusted consumer permit; ACL transaction, suspended token/Job, pre-resume verification и resume |
| Protected runtime | Candidate protected worker и DRMF library | Fixed model/profile, bounded generation/cancel/terminal, Job-owned lifetime; без arbitrary host commands |
| Recovery supervisor | Отдельные cleanup/quarantine candidates | Durable lease/journal, crash recovery, Job quiescence, exact restore и no-foreign-delete |
| Independent acceptance | Исторический R1 plan/ledger | Воспроизведение на том же SHA отдельным reviewer/machine и отдельное owner acceptance |

Имена интерфейсов ниже — архитектурные роли, не approved Rust API и не разрешение на реализацию:

- `ReleaseAuthenticator`: принимает exact policy/manifest/SBOM bytes и возвращает только проверенную release identity;
- `StageIssuer`: существующий `issue`, без передачи trust root от caller;
- `LaunchBroker`: единственный consumer `ProtectedSession`, владеющий ACL transaction и Job до restore;
- `RecoveryJournal`: append-only durable transitions с exclusive stage lease;
- `EvidenceRecorder`: фиксирует observed markers и ссылки, но самостоятельно не повышает gate статус.

## 7. Launch sequence и gates

| # | Gate | Required action | On failure |
|---:|---|---|---|
| 0 | Owner scope | Новое явное решение реактивирует R1 для beyond-local-only scope | Остаться NOT APPLICABLE; нет implementation |
| 1 | Exact release | Зафиксировать source commit, release ID, build ID, policy/manifest/SBOM и все artifact hashes | Deny; no staging mutation |
| 2 | Policy freshness | Проверить compiled anchor или approved signature scheme, expiry, revocation и source binding | Deny; no runtime-supplied trust root |
| 3 | Source verification | Pin и verify worker, model и каждую DLL до любой mutation | Deny; no partial stage cleanup по unverified path |
| 4 | Exclusive staging | Создать new private root, `ro`/`rw`, копировать только approved bytes, rehash и inventory | Quarantine identified partial stage; no automatic foreign delete |
| 5 | Permit | Выдать non-cloneable `LaunchPermit`, затем один `consume` в `ProtectedSession` | Duplicate/replay → deny |
| 6 | Baseline | Захватить inventory и security descriptors всех объектов, которые grant может изменить; вывести exact profile SID | Deny before first grant |
| 7 | Final recheck | Вызвать `recheck_before_launch` immediately before ACL/spawn; повторить inventory и expiry | Deny/quarantine при drift |
| 8 | Minimal grants | Arm transaction и применить только exact-SID least-privilege ACE на owned objects | Restore всех known objects; unresolved → quarantine |
| 9 | Suspended scope | Создать AppContainer process в suspended state и assign в owned Job с memory/process/time limits, `env_clear`, default-deny network/GPU | Terminate scope; restore; no fallback |
| 10 | Pre-resume proof | Независимо проверить TokenIsAppContainer, exact SID, zero capabilities, Job membership, handles, cwd, environment, DLL inventory и network/GPU policy | Не вызывать `ResumeThread`; terminate/restore/quarantine |
| 11 | Resume + handshake | Resume только после всех checks; DRMF v2 Hello/HelloAck с host-side build/worker/model binding | Close channels, terminate Job, restore |
| 12 | Real generation | Только admitted Generate на fixed staged GGUF; bounded Text, Cancel и Terminal | Cooperative cancel/owned Job escalation; no arbitrary Load path |
| 13 | Drain + Job exit | Получить terminal watermark, закрыть channels, дождаться **всех** процессов Job и reap | Timeout/kill owned Job; если quiescence unresolved — quarantine |
| 14 | Restore | Восстановить exact descriptors/control flags, независимо readback inventory/SDDL; только затем release/delete profile по approved policy | FAIL/quarantine; никакого masking или success marker |
| 15 | Evidence | Сохранить exact SHA/run/job/log/machine/reviewer и все hashes; independent review затем owner decision | Остаться NOT ACCEPTED; #159 не закрывается автоматически |

## 8. State machine

Предлагаемые состояния:

```text
Unauthenticated → Authenticated → Staged → PermitIssued → BaselineCaptured
→ Armed → Suspended → Running → Draining → JobExited → Restoring → Closed
```

Любой unresolved error переводит в `Quarantined`; из него нет automatic retry/delete.

| Transition | Разрешено | Условие |
|---|---|---|
| `PermitIssued → Suspended` | Только через `BaselineCaptured → Armed` | Baseline, exact SID, final recheck и minimal grants доказаны |
| `Suspended → Running` | Однократно | Все pre-resume token/Job/handle/env/network checks PASS |
| `Running → Closed` | **Запрещено напрямую** | Обязательны `Draining → JobExited → Restoring` |
| `PermitIssued → PermitIssued` | **Запрещено** | Permit reuse/replay denied |
| `Quarantined → Running` | **Запрещено** | Новый launch требует нового authenticated release/permit и owner-approved recovery |
| `Restoring → Closed` | Только после independent readback | Inventory, identities, descriptor bytes и control flags совпали |

## 9. File identity и ACL design

### 9.1 Identity и inventory

- Сохранять retained handle и независимо reopen path; сравнивать Volume Serial Number + File ID для retained и reopened objects.
- Проверять final path, DOS/UNC policy, object type, reparse/junction, hardlinks, delete-pending и duplicate/aliased identities.
- Handle каталога не считается immutable inventory. До grant, перед resume и после Job exit сверять recursive RO/RW/root inventory.
- Любой новый или исчезнувший object после baseline — stop/quarantine. Нельзя молча удалить его и объявить restore успешным.
- Share modes и ancestor handles должны быть reviewed на Windows: излишне restrictive handles не должны блокировать unrelated system operations, но ослабление share должно иметь adversarial tests.

### 9.2 Capture и grants

- До первого grant захватить все existing objects, которые recursive upstream grant может изменить: root/RO/RW, worker, model, все DLL и все RW descendants, с bounded inventory.
- Текущий candidate captures DACL. Будущий design должен явно решить и проверить owner/group/DACL/control flags для каждого mutated object; SACL не расширять молча и не требовать дополнительных privileges без owner decision.
- Grant только эффективный allow ACE для точного package SID; reject pre-existing effective grant, wrong SID, ALL APPLICATION PACKAGES, inherit-only подмену и нулевые/избыточные masks.
- Не изменять parent/system ACL вне owned stage. Ancestors pin для identity, не для broad grants.

### 9.3 Restore

- Восстанавливать по retained handle, где возможно, но отдельно проверять, что path всё ещё names тот же object.
- При partial grant попытаться restore **всех** known objects даже если inventory check уже failed; собрать все ошибки, не останавливаться на первой.
- Сравнить исходные descriptor bytes, DACL bytes и control flags. Текущая candidate mask `0x150c` подлежит first-party review; будущая приёмка не должна маскировать неожиданные bits или normalize baseline.
- `SE_DACL_AUTO_INHERITED` и остальные inheritance/protected flags восстанавливаются точно. Исторический `0x0004 → 0x0404` остаётся FAIL, пока exact readback не докажет обратное.
- Независимый reader фиксирует полный inventory и SDDL/control state до/after. Readback selected known targets — только PARTIAL, не полный `acl_rollback`.
- Profile deletion только после Job-wide quiescence и успешного restore. При любом unresolved state — quarantine, не cleanup ради зелёного результата.

### 9.4 Обязательная fault matrix

- Failure перед первым grant, после каждого grant, перед/после spawn, перед/после resume.
- Panic, cancel, blocked IPC, deadline, OOM, root/child exit и inability to query Job.
- Rename/replace/hardlink/reparse до capture, между capture/arm, после grant и во время restore.
- Новый RW object после grant; inherited ACE; external ACL editor; missing handle; failed restore readback.
- Process kill mid-grant/mid-restore и отдельно power-loss/OS-crash model. Process kill сам по себе не доказывает power-loss atomicity.

## 10. Recovery и quarantine

**PROPOSED:** durable authenticated append-only journal и exclusive stage lease до любого beyond-local-only launch.

Journal должен связывать release/build ID, stage root, Volume/File IDs, hashes baseline descriptors, transaction state, profile/Job identity и монотонный sequence. Каждая transition flush/sync до зависимого действия. Journal не содержит prompts, model bytes, secrets или signed URLs.

Recovery supervisor:

1. Получает exclusive lease и проверяет exact stage identity.
2. Убеждается, что owned Job quiescent; неизвестное состояние — quarantine, не restore вслепую.
3. Восстанавливает все известные descriptors и выполняет independent readback.
4. Никогда не удаляет path, чья identity изменилась или неизвестна.
5. Сохраняет unresolved evidence для independent reviewer; automatic retry запрещён.

Это реализует REQ-033 только после фактического restore integration test и crash/fault evidence; наличие journal само по себе не PASS.

## 11. DRMF v2 и worker contract

- Использовать существующие strict bounded frames: Control до 1 MiB, Text до 64 KiB, versioned header, no resync после malformed frame.
- Inherited pipes: stdin — control commands, stdout — DRMF Text, stderr — DRMF Control; plain-text logs и prompts в binary channels запрещены.
- `generation_id` и `sequence` — `u64` с protocol validity rules; Terminal содержит обязательный `through_sequence`, соответствующий фактически emitted Text.
- Control и Text channels имеют independent backpressure; host fair-poll и bounded disconnect/timeout не оставляют orphan generation.
- `HelloAck` подтверждает только version/build compatibility. executable trust происходит из pinned bytes, authenticated manifest и OS token/Job, не из self-reported capabilities.
- Host связывает session с `ProtectedSession::expectations()`: build ID, worker SHA-256 и model SHA-256. Если потребуется wire extension для hashes, это отдельный versioned contract review; silent wire change запрещён.
- Protected worker не принимает user model path/arguments и не загружает arbitrary artifact по DRMF `Load`.
- Cancel linearization фиксирует порядок admission → cancel request → terminal commit. Cancel в prefill и decode проверяется на cooperative token boundaries; late Cancel после Completed не меняет уже committed terminal. Hard interruption внутри llama.cpp и zero additional native calls не заявляются без отдельного proof.
- GGUF parsing происходит только внутри isolated worker. Host hashing байтов не считается parsing. Corruption/OOM/oversized metadata tests обязательны.
- Первый protected inference target — CPU. Vulkan/GPU и network capabilities остаются denied до отдельной owner policy и physical acceptance.

## 12. Evidence и acceptance matrix на текущем Base

| Gate | Required proof | Статус для этого design | Минимальные negative cases |
|---|---|---|---|
| Product scope | Новое owner decision для beyond-local-only | **NOT APPLICABLE сейчас / PROPOSED future** | Попытка implementation без scope decision → rejected |
| TRUST-01 | Authenticated policy/manifest/SBOM, revocation, exact source, one-use permit | **PROPOSED / NOT RUN** | Forged/expired/revoked/replayed permit и manifest |
| SEC-01 file identity | Integrated stage/ancestor/inventory/TOCTOU proof | **PROPOSED / NOT RUN** | Replace, rename, hardlink, junction, alias, parallel writer |
| SEC-01 ACL | Exact SID, full recursive capture, partial/post-grant failures, exact restore | **PROPOSED / NOT RUN**; исторические результаты только PARTIAL/STALE для Base | Partial grant, new RW после grant, inheritance drift, failed readback |
| Token/Job | Suspended pre-resume proof и Job-wide exit | **PROPOSED / NOT RUN integrated** | Wrong SID/capabilities/Job/handle/env; child escape; blocked IPC |
| DRMF protected | Actual protected worker handshake/generation/cancel/terminal | **PROPOSED / NOT RUN** | Wrong build/channel/bounds/replay; prefill/decode cancel race |
| Real GGUF | Protected load/generate/cancel/unload и measured backend | **PROPOSED / NOT RUN** | Corrupt/model substitution/OOM/timeout |
| Recovery | Durable lease/journal и фактический restore после faults | **PROPOSED / NOT RUN** | Kill mid-grant/restore, stale lease, rebound path, power-loss model |
| Supply chain | Worker/model/каждая DLL/SBOM signature или approved digest provenance | **PROPOSED / NOT RUN** | Added/removed/changed DLL, wrong SBOM/source |
| Independent acceptance | Same-SHA reproduction, raw logs, reviewer/machine identity | **NOT RUN** | Missing reviewer/log/SHA mismatch → NOT ACCEPTED |
| Owner acceptance | Отдельное явное решение после independent review | **NOT RUN** | Review не подменяет owner decision |

Минимальный evidence packet для будущего candidate:

- полный Base/Head/checkout SHA, upstream pins, clean diff и exact command;
- run/attempt/job и raw log links, Windows/runner image/toolchain/machine identity;
- policy/manifest/SBOM SHA-256, worker/model/каждая DLL SHA-256 и bytes;
- trusted issuer identity, permit consume proof, expiry/revocation evidence;
- exact AppContainer SID, token/capabilities/Job/handle pre-resume records;
- полный ACL inventory, SDDL и control flags before/after, включая полный `acl_rollback` marker;
- DRMF version/build/generation/sequence/terminal evidence без prompts/secrets;
- real GGUF load/generate/cancel/unload metrics и negative corruption/OOM logs;
- independent reviewer identity и reproduction на том же SHA, затем отдельное owner decision.

## 13. Порядок работ только при будущей реактивации

1. **Owner decisions first.** Scope, trust anchor/key custody, sandbox backend, staging lifetime, network/GPU и independent reviewer.
2. **Trust anchor + fresh disposable staging.** Сначала доказать authenticated issuance и exact ACL restore negative matrix на disposable objects; fresh staging снижает inheritance risk, но не отменяет restore proof.
3. **Fixture launch integration.** Подключить one-use permit к suspended AppContainer/Job без real model; доказать token/Job/handle/env и teardown faults.
4. **Protected synthetic DRMF.** Handshake, bounds, wrong build, cancel races, blocked channels и Job-wide exit.
5. **Real CPU GGUF.** Load/generate/cancel/unload, corruption/OOM и measured metrics только после предыдущих gates.
6. **Independent acceptance и owner decision.** Затем отдельно рассматривать GPU/network/marketplace/multi-user; никакого автоматического release.

**Рекомендация сейчас: NOT IMPLEMENTING.** Документ может быть reviewed как future design, но не является основанием начать protected-launch code.

## 14. Открытые решения владельца

| Decision | Fail-closed default / recommendation |
|---|---|
| Реактивировать ли R1 и для какого exact beyond-local-only scenario? | Сейчас **NO / NOT APPLICABLE** |
| Compiled digest anchor или signature scheme? Key custody, rotation и revocation transport? | Не принимать runtime-supplied roots; scheme требует отдельного review |
| sandboxrs default и MXC alternate: exact verified backend и allowed fallback? | Нет silent fallback; фактический backend должен быть observed |
| Fresh disposable stage или persistent stage? | Предпочтителен fresh disposable stage; exact restore всё равно mandatory |
| Требуемый owner/group/DACL/SACL и inheritance baseline? | Least privilege; без broad system/parent changes и без masking flags |
| Network и GPU policy? | Default deny; каждое исключение отдельно authenticated и physically tested |
| Durable journal/lease и recovery supervisor обязательны? | Required до untrusted code execution |
| Полный DLL/SBOM inventory и signature/provenance format? | Нет launch с неполным inventory |
| Independent reviewer/machine и owner acceptance? | Оба обязательны; self-review недостаточен |

## 15. Owner review checklist

- [ ] Подтверждено, что текущий local-only Portable остаётся R1 **NOT APPLICABLE**.
- [ ] Документ не интерпретируется как разрешение на code, merge, release или закрытие #159.
- [ ] Текущие primitive/candidates отделены от PROPOSED integrated architecture.
- [ ] Threat model и fail-closed state machine приняты или возвращены на revision.
- [ ] Открытые decisions в разделе 14 получили явные ответы перед любой implementation.
- [ ] Исторические fixture results не перенесены как current exact-head acceptance.
