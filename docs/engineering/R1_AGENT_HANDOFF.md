# R1 security / first-console: обязательный handoff для агентов

Статус: инженерная работа, **NOT Release Ready**. Репозиторий `dreamkinRU/drmLLMstudio`; [PR #154](https://github.com/dreamkinRU/drmLLMstudio/pull/154) — Draft, не сливать. Владелец разрешил сохранять знания для будущих разработчиков. Этот документ **не предоставляет разрешений на merge, публикацию релиза, изменение main/base или обход security gates**.

## С чего начать каждый новый сеанс

1. **Фактически** запросить GitHub `get_pr_info` для PR #154, получить head/base/Draft/merge. Не полагаться на SHA из диалога. Базовые проверенные значения на 2026-12-12: HEAD `57231a320393c2cbabccfe5b0c67e22af6432b5e`, Base `cf6b3f1bbb39f11a63779ca747834334995f5edd`; новый коммит меняет этот checkpoint.
2. Прочитать [журнал доказательств](R1_EVIDENCE_LEDGER.md), [план фактической приёмки](R1_NATIVE_ACCEPTANCE_PLAN.md), [общий регламент](DEVELOPMENT_REGULATION.md), [acceptance gates](../quality/ACCEPTANCE.md), [SEC-01](../core/SEC_01.md), [спецификацию продукта](../../ROADMAP.md).
3. Установить фактическую доступность Rust, Windows, сети, GitHub Actions и исходников. `cargo`/Windows нельзя предполагать; локальные Python/unit/source tests **не доказывают** Win32 ABI, ACL rollback, изоляцию Job, DRMF или реальную inference.
4. Прочитать исходный production launcher, prepare scripts, upstream sandbox и lockfiles **до** правок. Записать исходные SHA, tree, worktree/ветку, команды, времена и исходные логи.
5. Работать по одному воспроизводимому blocker-цепочке: `trusted release → staged file identity → exact SID/ACL → protected spawn/Job → DRMF → model inference → teardown/rollback`. Не тратить серии проходов на переименование mock PASS в gate PASS.
6. Не путать `PASS`, `PARTIAL`, `NOT RUN`, `UNAVAILABLE` и `STALE`. На каждой проверке фиксировать build SHA, toolchain, runner image, run/job/log refs, source commit, время и ограничения.
7. Изменять только разрешённую ветку, не main/base; использовать атомарный `create_blob → create_tree(base_tree) → create_commit(parent) → update_ref(expected_sha, force=false)` для согласованного пакета. Остановка при SHA drift; без force. PR #154 сохранить Draft, не merge.
8. После подтверждённого этапа обновлять **все три R1-документа**, ссылаться на фактическое доказательство, фиксировать остаточные риски и checkpoint; следующий агент продолжает с этих файлов, а не с догадок о прошлых чатах.

## Важные технические факты (проверены исходниками, но не полноценной Windows-приёмкой)

- Upstream `sandboxrs-windows` закреплён на `81e14e5567fab1b88236e0b89c6741e8aa5f8f58`. В нём `src/backend/appcontainer/mod.rs::build_state` вызывает `compile::apply_grants` до запуска; `compile.rs` вызывает `rappct::acl::grant_to_package` рекурсивно. Происходят изменения DACL, включая вложенные объекты. **Проверенное восстановление не встроено в upstream**.
- `tools/sandbox-compat/prepare_upstream.py` изменяет pinned upstream для CI-кандидата: убирает широкие системные ACL grants, ужесточает обработку reparse/failures, Job limit и suspended token/Job check. Это трансформация исходника; не подтверждение полномочий безопасности в production.
- `tools/sandbox-compat/production_launcher.rs` (исходный Git blob `190aa4f73b02e65b7d517c71ec8ed05aed49363c`) проверяет SHA256 worker/model, затем строит AppContainer state, spawn, DRMF exchange, scope cleanup. Сам по себе не имеет доверенного Release/LaunchPermit, полную DLL inventory или гарантированный DACL rollback.
- Локальные кандидаты R1.1–R1.11 содержат Python manifest/metadata/staging preflight, Win32 identity/ACL модели, нативные Rust FFI файлы, source injector, синтетический DRMF fixture worker. **Они ещё не опубликованы в PR #154 и не компилировались на Windows.** Не считать их утверждёнными исходниками репозитория. Архив R1.11 известен под именем `r1_combined_v9_local_candidate.zip`, patch `r1_combined_v9.patch`, SHA256 patch `f65ce772aa5458e6b95b28f52f015378c64faf08a876ff1cbd23f74a7d551530`. Имена локальной среды не являются постоянными ссылками; разработчик должен получить архив как приложенный артефакт, независимо сверить SHA и полноту diff перед переносом.
- `native_release_boundary.rs` содержит только неинстанцируемый Rust ownership-контракт: `VerifiedRelease → VerifiedStaging → LaunchPermit → ProtectedSession`. Отсутствие доверенного конструктора — **осознанный отказ от ложной авторизации**. Нельзя создавать разрешение из digest, переданного ненадёжным IPC.
- DRMF reference fixture (R1.1) и синтетический stdio worker **не являются** реальной GGUF inference и не закрывают LLM/CHAT readiness. Не рекламировать Cancel при отсутствии реальной обработки после Generate.
- Python `trust_manifest.py` использует digest policy, поданный извне; Python privacy/constructor не является криптографической или OS trust boundary. Транзакционный Python ACL backend не интегрирован в настоящий `build_state`.

## Кто выполняет что

- Инженер доверенной цепочки: фиксирует policy/signature/key trust anchor, revocation freshness, manifest/SBOM и DLL inventory; проектирует нативный доверенный конструктор и **потребляемый ровно один раз** LaunchPermit.
- Windows security engineer: фиксирует FFI ABI, реальную handle identity, reparse/hardlink/rename races, exact profile SID, capture-before-grant, rollback всех затронутых DACL и inheritance, Job-wide quiescence. Любая неудача rollback → fail closed, quarantine.
- Runtime engineer: связывает **подтверждённое** разрешение с production launcher; реализует/проверяет DRMF v2, Cancel/timeout/terminal watermark, реальный GGUF CPU inference, staging worker/model DLL.
- Independent reviewer: запускает gates на **той же конкретной ревизии** с независимыми сырьевыми логами, отмечает отличия от baseline и не принимает source assertions вместо поведения.

## Обязательные запреты

Не менять PR Draft/merge/main/base без отдельного разрешения; не ослаблять SEC-01/TRUST-01/CHAT-06, не подменять native тесты mocks; не доверять артефактам PR в привилегированном контексте; не расширять broad system ACL и не отключать token/Job checks. Не удалять staging после smoke, если rollback/quarantine не доказаны. Не экспортировать необработанные секреты в logs/SBOM. Не выдавать исторические CI (на `57231a3`) за тесты локального R1.11.

## Первое действие после получения Windows-среды

Собрать и применить полный **проверенный** R1 patch к exact checkout, запустить compile-only `cargo check` на pinned Rust toolchain, исправить ABI/type errors и обновить manifest. Затем провести минимальные negative trust/file identity/SID/ACL fault cases в одноразовом runner, только после этого production DRMF и реальную inference. Полная матрица: [R1_NATIVE_ACCEPTANCE_PLAN.md](R1_NATIVE_ACCEPTANCE_PLAN.md). До этого статус **BLOCKED**.


## Windows evidence: 2026-12-12, PR #160

Source dae2b73df8e81fe684eae75c98a28221fd39baba: [run 48918875359](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48918875359), Windows job 150452728786 FAIL path identity, real GGUF worker compile PASS (not executed), Linux job 150452729105 PASS. Job window 553 s, runner sum 556 s.

Source e170064549320a15ad223771bda5fe7756219c43: [run 48919338945](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48919338945), Windows job 150454295752 FAIL independent ACL readback for ro; native path unit PASS, real worker compile PASS, wrong worker/model digest, precancel, wrong build, scope exit and synthetic DRMF result PASS. Linux job 150454295993 94/94 PASS. Job window 463 s, runner sum 468 s (second-resolution timestamps, queue excluded). Stage quarantined. No real inference or full ACL acceptance.

Confirmed verification gap: native rollback compared ACL bytes and protected bit only, omitting other DACL control flags. New candidate checks present/defaulted/auto-inherit-request/auto-inherited/protected flags and reports mismatches; independent SDDL comparison retained with control-flag diagnostics. This is diagnostic hardening, not a proven restoration fix. Exact cause of observed SDDL difference remains unknown. TRUST-01/SEC-01 and release BLOCKED. Continue on stacked Draft PR #160, not PR #154/main/base.


## Windows inheritance evidence — run 48920328958

Source `4632e13cbc4be464d91a70a226012dc7341d351f`, [Windows job 150457653380](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48920328958/job/150457653380) FAIL: all five captured targets have identical ACL bytes but control 0x0004 -> 0x0404 (SE_DACL_AUTO_INHERITED). Native abort and quarantine confirmed. Worker/model digest rejection PASS; subsequent cases not accepted. Linux job 150457653750: 95 tests PASS, 0.290 s test runtime. Job window 694 s, runner sum 696 s, Windows 690 s; queue excluded. New candidate records flags immediately before rollback, adds separate disposable PowerShell no-op inheritance probe (may not exercise a native write if provider optimizes it), and rejects pre-cancel before ACL mutation/spawn. Exact restoration fix still NOT PROVEN; do not normalize baseline or mask 0x0400. Real inference NOT RUN; trusted issuer and one-use permit NOT IMPLEMENTED. Release BLOCKED. Next: isolate grant versus restore transition, test exact descriptor restoration on disposable objects, then protected real decode and trust acceptance.


## Windows evidence — run 48939415877

Source 01ef0c49edab3f62fa416f3ff128d53d8e555c04, [run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48939415877), Windows job 150520466919 FAIL, 563 s; Linux job 150520467137 95 PASS in 0.119 s, job 5 s; window 563 s, runner sum 568 s. Independent Set-Acl no-op on fresh probe root changes AutoInherited false to true; child and leaf unchanged after parent operation. All five stage targets already 0x0404 before restore, ACL bytes changed; after restore bytes equal but control remains 0x0404. Precancellation and digest negatives PASS; quarantine confirmed. Candidate replaces ACL-only SetSecurityInfo restore with SetKernelObjectSecurity on retained original descriptor, preserving exact readback mask and identity checks; attempts retained-object restore even if pathname rebound. This is an experimental API change, NOT proven to preserve control flags on NTFS. No baseline normalization or flag masking. Real inference and trusted issuer remain blocked pending prior mandatory gates. Source regression added; new Windows result required.


## Run 48940388406 — intermediate evidence

Source 73b76028d1a9b5428ab39fa1c2a39d6014635218. Linux job 150523658644: 96 tests, 1 failure, 0.136 s; stale source assertion in test_r1_native_integration.py expects SetSecurityInfo instead of SetKernelObjectSecurity. Updated assertion to require the replacement API, retaining descriptor lifetime and strict readback tests. Windows job 150523658391 was compiling at observation; runtime logs unavailable (404 BlobNotFound), not a runtime failure or PASS. No exact rollback acceptance yet. Do not start another expensive API experiment before collecting this Windows result. If it fails, evaluate creation-time scoped security descriptors on exclusive disposable objects, with original source ACL unchanged; this is a distinct architecture requiring acceptance, not baseline normalization. TRUST-01 and real inference remain incomplete.


## Completed Windows evidence — 48940388406 / 48940518307

Windows jobs [150523658391](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48940388406/job/150523658391) (73b76028) and [150524099932](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48940518307/job/150524099932) (50529802) both SUCCESS, actual logs reviewed. Both show original 0x0004 -> grant 0x0404, then successful strict native descriptor restoration and independent known-target SDDL readback, digest negatives, precancel, wrong build, synthetic result and scope exit PASS. No-op Set-Acl still reproduces inheritance drift. Full acl_rollback marker remains not_run; no real inference or trusted issuance acceptance. Native five targets include marker; independent PowerShell covers four persistent objects. prepare_upstream.py removes apply_baseline_readonly call and implementation; this is candidate-specific, not proof of production-wide coverage. Remaining gates include hardlinks, partial grants, new RW entries, failure teardown, exact SID and trusted issuer. Do not mask flags. Run 48940388406: Windows 703s, Linux 4s (95/96 FAIL), job window 703s, runner sum 707s. Run 48940518307: Windows 678s, Linux 5s (96/96 PASS 0.127s), window 679s, runner sum 683s; queue excluded. Release BLOCKED.


## SEC-01 candidate after a9d6a58

Handle-based FileStandardInfo rejects non-directory link counts other than one and delete-pending targets at capture and inventory recheck. ACL transaction starts unarmed; arm checks inventory immediately before build_state, and Drop restores only armed transactions. Retained descriptor API and strict control mask unchanged. Source regression added; native compile/runtime NOT RUN on this candidate. This does not eliminate concurrent hardlink races or prove partial-grant recovery. Exact SID, native fault cases, real inference and trusted issuer remain open. Release BLOCKED.


## SEC-01 follow-up on 377bfc7

Run 48954089542 Linux job 150567877078: 97 tests, 1 failure, 0.137s. Exact injection test expected two check_inventory calls; arm now replaces the pre-grant call and checks inventory internally. Corrected count and ordering assertions. Added actual disposable NTFS hardlink negative in production stdio acceptance: model alias in RW, exact capture rejection required, alias removed before normal cases. This tests an alias across RO/RW, not an external-stage alias or concurrent race. Windows job 150567876837 in progress at observation; new candidate not yet accepted. Partial grant, exact SID, new RW and failure teardown still open. Real inference NOT RUN, TRUST-01 incomplete. Release BLOCKED.


## SEC-01 evidence and partial-grant candidate

Run 48954089542 Windows job 150567876837 SUCCESS 672s; Linux 4s FAIL 96/97; runner sum 676s. Run 48954318409 Windows job 150568618031 SUCCESS 438s, Linux job 150568618196 SUCCESS 97/97 in 0.135s, job 6s, runner sum 444s, critical path 438s. Actual Windows logs confirm hardlink_rejection, digest negatives, precancel, build rejection, scope exit, synthetic result and known-target readback PASS. Full acl_rollback still not_run. New fixture-only thread-local one-shot fault returns error immediately after first successful real grant in pinned upstream grant_recursive; acceptance requires exact error and survival of armed Drop restoration. No production fault switch. New candidate compile/runtime NOT RUN; external alias, exact SID, new RW and full rollback matrix remain open. Real inference NOT RUN, TRUST-01 incomplete. Release BLOCKED.


## Windows acceptance evidence 2026-12-12 — source 8f48a419

[Run 48971372160](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48971372160) completed SUCCESS. Windows [job 150622750886](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48971372160/job/150622750886) SUCCESS 692s; Linux [job 150622751321](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48971372160/job/150622751321) SUCCESS (97/97 regressions, test runtime 0.136s), job 5s. Critical path 692s, runner sum 697s, queue excluded. Windows log proves `production_stdio.partial_grant_rollback=pass`: injected error after first actual grant; pre-restore diagnostics: RO three objects original=0x0004 current=0x0004 bytes_equal=true, RW directory and marker original=0x0004 current=0x0404 bytes_equal=false; armed Drop successfully restored before marker and later protected synthetic DRMF success. Hardlink RO/RW rejection, worker/model digests, precancel, wrong build, scope exit and independent known-target SDDL readback PASS. `production_stdio.acl_rollback=not_run` remains explicitly unaccepted for full ACL lifecycle. Windows step timings: fixture worker compile 312s, protected stdio smoke 308s, upstream compile 20s, pinned path unit 14s, dependency fetch 12s, Rust setup 11s. Previous Windows 438s; increase 254s (+58%), causal attribution NOT PROVEN.

New CI-only acceptance candidate adds a same-volume hardlink pointing outside staging and a late RW entry after native snapshot before arm; requires exact negative outcomes and removes test objects. No production trust grant. New candidate native compile and behavior NOT RUN until fresh Windows CI. Exact AppContainer SID attribution, post-grant RW mutation, crash/restore fault injection, real GGUF inference, issuer-owned one-use LaunchPermit, complete DLL inventory and full SEC-01 remain OPEN. Release BLOCKED.


## CI 48981279044 — compile correction

Windows job 150654497007 FAIL: two E0603 errors, fixture sibling cannot call private verify_digest. Runtime external hardlink and late RW scenarios NOT RUN. Linux job 150654496821 PASS 98/98 in 0.162s. Job durations [{"id":150654496821,"seconds":3},{"id":150654497007,"seconds":63}]. Fix limited to hash-locked disposable fixture injection: pub(super) visibility for verify_digest, original production source unchanged. Mock injection and assertion updated. Fresh native CI required; no gate relaxed. Release BLOCKED.


## Verified Windows CI 48981759721 — 2026-12-12

On [PR #160](https://github.com/dreamkinRU/drmLLMstudio/pull/160), exact source `8f8eeb0c7c49699ae9830cf9aa96434c3aac1a6d`, [run 48981759721](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721) completed SUCCESS. [Windows job 150656031728](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031728) SUCCESS, 463 seconds (13:48:45–13:56:28 UTC); [Linux job 150656031803](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031803) SUCCESS, 98/98 tests in 0.123s, job 4 seconds. Runner sum 467s; critical-path window 463s; workflow wall 468s (13:48:41–13:56:29 UTC). Queue not included in runner sum. Windows Rust 1.100.1, pinned upstream compile, actual native source, synthetic worker and real-worker **compilation only** succeeded. The previous E0603 error is resolved.

The Windows raw log independently shows `production_stdio.external_hardlink_rejection=pass`, `production_stdio.new_rw_inventory_rejection=pass`, `production_stdio.partial_grant_rollback=pass`, `production_stdio.acl_known_target_readback=pass`, digest negatives, precancel, wrong build, synthetic transport and scope exit PASS. External hardlink is a **pre-existing same-volume alias**; late RW entry is inserted **after snapshot but before arm/grant**. Neither proves post-grant creation races. `production_stdio.acl_rollback=not_run` remains explicit. The separate PowerShell Set-Acl no-op inheritance probe changed the root descriptor control flags, so no-op behavior cannot establish restoration correctness. The staged test directory was retained, not deleted.

Read-only source review on this SHA confirms `native_release_boundary.rs` has no trusted constructor/issuer, no one-use permit wired to launcher, and `drm-stdio-real-worker.rs` was compiled **not run**. Real protected GGUF decode, authenticated DLL inventory, exact SID attribution, full restoration under faults and independent release acceptance remain open. **SEC-01 PARTIAL, TRUST-01 PARTIAL, Release BLOCKED.** Do not merge or modify PR #154/main/base. Continue from this evidence, not the earlier E0603 result.

## First Console G3 integration · 2026-12-13

The integration branch combines [R1 #160](https://github.com/dreamkinRU/drmLLMstudio/commit/0b86f072bc596eab8e4994191ae1e2a4dab0d9d8) and [cancellation #158](https://github.com/dreamkinRU/drmLLMstudio/commit/28261fbf099d75f1572da92cd238ce960af7336b) on [cached main](https://github.com/dreamkinRU/drmLLMstudio/commit/9d89b86f763e9ccf07ff87e7e7068ccf7675f974). The [R1 Windows log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244258) and [Linux regressions](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244607) describe the source PR only. Its exact SID check covered seven targets. Partial-grant rollback and recursive inventory readback passed. **Full rollback NOT RUN, real GGUF inference NOT RUN, authenticated release permit missing. SEC-01 and TRUST-01 PARTIAL. CHAT-06 and release BLOCKED.**

Keep the single worker reaper, negotiated session, and deny-default desktop. Revocation before dispatch is local. Only a flushed Generate may be followed by one matching Cancel. Preserve unresolved write errors through writer close. G3 +1 introduces no trusted issuer or positive generation path.


## G2-01 candidate — per-scenario independent ACL readback

PR #164: separate CI fixture host invocation for each of nine existing scenarios; compare the original persistent stage inventory and exact SDDL after each successful host exit, before the next scenario. Retain quarantine and full rollback NOT RUN marker. No production ACL changes. Windows execution and source regressions NOT RUN at publication; SEC-01/TRUST-01 PARTIAL, release BLOCKED. Post-grant new objects and crash recovery remain outside scope.


G2-01 source regression: [job 151095541352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49118938077/job/151095541352), head e47f936c, 97/98 passed (0.063s), teardown guard rejected Remove-Item used for environment cleanup. Replace with process environment API; retain guard unchanged. Windows and Final logs unavailable while running at observation. New candidate NOT RUN; SEC-01/TRUST-01 PARTIAL.


## Product First resident candidate v0.1.0 — separate local scope

See [resident candidate handoff](PRODUCT_RESIDENT_V010.md). This explicitly local, user-selected GGUF path does not change protected staged DRMF admission or establish a trusted release. New Windows and physical GPU evidence pending; existing R1 gates remain unchanged.


## Local Product First Portable 0.1.5 — PR #193

See [product candidate details and evidence](PRODUCT_RESIDENT_V010.md#product-first-015--per-turn-response-policy-and-native-placement-evidence). Response policy and placement diagnostics are confined to the local resident path. No protected release permit, AppContainer or ACL/admission changes; native and physical Qwen acceptance remain pending. Existing R1 gates remain unchanged.
