# R1 — журнал доказательств и потерь контекста

**Политика:** evidence ledger immutable по смыслу: исторический результат не переписывать новой трактовкой, а добавлять новую запись с проверенным SHA/логом и исправлением. Не выдавать статус отдельного теста за gate acceptance. Данные ниже собраны из реальных GitHub PR/CI и локальных проверок; указано происхождение.

## Текущая опорная ревизия (до публикации этой документации)

Репозиторий `dreamkinRU/drmLLMstudio`, [PR #154](https://github.com/dreamkinRU/drmLLMstudio/pull/154), head branch `integration/first-console-rc1`, base branch `integration/p0-20261210`. Проверенные HEAD `57231a320393c2cbabccfe5b0c67e22af6432b5e`, Base `cf6b3f1bbb39f11a63779ca747834334995f5edd`, merge ref `d2d739a4198d579e5ecb6b8f8353823f80ce6c23`; Draft open, not merged. Старый HEAD — это baseline для нижеприведённых CI и **не является** R1.11. При следующем коммите сверять фактический новый SHA, не подменять его этой записью.

Exact Git blob на этом HEAD:
- `tools/llama-native/Cargo.toml`: `05995862d9979b57513da4fdd9c22ddf85aa0348`.
- `tools/sandbox-compat/production_launcher.rs`: `190aa4f73b02e65b7d517c71ec8ed05aed49363c`.
- `tools/sandbox-compat/prepare_native_fixture.py`: `70a94c03af9d8749256abaac40558e3971fb3571`.
- Pinned upstream `sandboxrs-windows`: `81e14e5567fab1b88236e0b89c6741e8aa5f8f58`.

## Историческая CI evidence, только опубликованный HEAD

| Workflow | Run | Job | Результат | Runtime |
|---|---:|---:|---|---:|
| [Vulkan](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760857) | 48902760857 | 150397737085 | success | 418.523 s |
| [Native llama](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760891) | 48902760891 | 150397737502 | success | 392.044 s |
| [Desktop](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760848) | 48902760848 | 150397737180 | success | 350.125 s |
| [Core](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760850) | 48902760850 | 150397737015 | success | 164.150 s |
| [Sandbox](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760846) | 48902760846 | 150397736697 | success | 87.727 s |
| [Smoke](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760926) | 48902760926 | Windows 150397736898, Linux 150397737136 | success | 68.716 / 17.750 s |
| [Browser](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760829) | 48902760829 | 150397736527 | success | 47.641 s |
| [Telemetry](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902760930) | 48902760930 | Windows 150397737105, Linux 150397736696 | success | 45.904 / 10.344 s |

Из фактических предшествующих разборов: parallel critical path **418.534 s** (время окна с учётом границ), суммарное время runners **1602.924 s**. Сравнение с предыдущим HEAD: **171.461 s** parallel, **661.019 s** runners; +247.073 s (+144.1%) и +941.905 s (+142.5%). Точные причины cache MISS против HIT не установлены; не объявлять это доказательством неверной cache key без дополнительных данных. Эти результаты **не проверяют** неопубликованные кандидаты R1.1–R1.11.

## Локальные поколения кандидата (не Windows acceptance)

| Пакет | Проверенные Python-тесты | Итог | Ограничение |
|---|---:|---|---|
| R1.1 | Fixture/изоляция в опубликованном Sandbox CI | PARTIAL native fixture | Не production launcher/inference |
| R1.3 | 48/48 | local PASS | Manifest/staging/mock, synthetic transport |
| R1.4 | 60/60 | local PASS | Строгий SID, ACL scope и negative scenarios |
| R1.5 | 66/66 | local PASS | Injection rollback, collision handling |
| R1.6 | 67/67 | local PASS | No unsafe staging deletion; Rust type skeleton |
| R1.7 | 75/75 | local PASS | File ID → Python ACL backend / inventory |
| R1.8 | 77/77 | local PASS | Rust native file identity source candidate |
| R1.9 | 81/81 | local PASS | Rust DACL source candidate / teardown injection |
| R1.10 | 85/85 | local PASS | Reopen pathname, ro/rw inventory, duplicate protection |
| R1.11 | **89/89 (5 runs)** | local PASS, median **0.975463 s** full Python process | Win32 sharing, File ID alias; Rust/Windows NOT RUN |

R1.11 package: `r1_combined_v9_local_candidate.zip`; unified patch: `r1_combined_v9.patch` (SHA256 `f65ce772aa5458e6b95b28f52f015378c64faf08a876ff1cbd23f74a7d551530`). Local patched-tree check: 32 files / 3605 added lines, `git apply --check`, actual `git apply` against isolated exact Cargo baseline, `git diff --check`, Python syntax and ZIP manifest PASS. **No full GitHub checkout was used for this application test.** ZIP and patch are not in GitHub; references here preserve identifiers, not downloadable artifact contents.

## Gate matrix — as of 2026-12-12

| Gate | State | Actual blocking reason |
|---|---|---|
| R1 File Identity / TOCTOU | PARTIAL | Windows handle lifetime/ABI, rename/alias/junction adversarial execution missing |
| R1 ACL/SEC-01 | PARTIAL | Real exact SID, inherited ACEs, all failures, Job quiescence + proven DACL restoration missing |
| TRUST-01 | PARTIAL | Signed/trusted policy anchor, revocation freshness, SBOM, authenticated DLL inventory, one-use native permit missing |
| DRMF production | NOT RUN | Synthetic fixture, no real protected transport evidence |
| LLM real GGUF | NOT RUN | Fixed text worker != inference |
| CHAT-06 / G3 | BLOCKED | No actual user generation readiness gate/UI/history E2E |
| R1 release readiness | **BLOCKED** | Mandatory trust/security/native acceptance unfulfilled |

`UNAVAILABLE` (Rust toolchain/Windows locally) != `FAIL` (verified incorrect behavior), != `PASS`. Publication of these docs is not acceptance.

## Newly demonstrated failure modes / lessons

- A file handle with matched File ID does not guarantee its pathname still resolves to that file; reopen and compare pathname File ID.
- A directory handle does not make its contents immutable. Inventory must be tracked and checked before granting and after scope; new `rw` objects may inherit ACEs, requiring quarantine/fail closed.
- Do not hold drive-root ancestor handles without FILE_SHARE_WRITE: may interfere with unrelated Windows operations; prohibit FILE_SHARE_DELETE for pinned path components when safe, but prove semantics.
- Do not snapshot only root/ro/rw: recursive upstream grant also modifies descendants. Must bind snapshots to same File IDs; reject duplicate identities.
- `build_state` grants ACL *before* spawn. Rollback must cover build_state errors, spawn errors, panic and cleanup; root process exit != whole Job quiescence.
- A source injector must be transactional; never delete a file whose identity was not exclusively created or which another process replaced, even if its contents match.
- Never delete staging on a transport smoke PASS when ACL rollback is NOT RUN.
- Synthetic worker advertises Cancel but has not demonstrated runtime cancellation; advertised protocol capabilities must match implementation.
- Historical CI PASS for pinned source does not prove a separate offline branch or local patch.

## Evidence requirement for next entry

| Field | Required |
|---|---|
| Commit/ref | GitHub full HEAD and base; exact upstream pin, model and worker blobs |
| Environment | Windows runner/image, Rust version/target, filesystem, policy/SID source |
| Execution | Exact command, run/job IDs, job steps and raw logs, exit status |
| Trust | policy provenance/signature/expiry/revocation/SBOM/DLL hashes, identity pins |
| Security | suspended token/Job checks, denied operations, before/after DACL/ACE, scope empty |
| Protocol | handshake/version, channel, generation/watermarks, cancellation, exit/timeout |
| Performance | elapsed wall time and runner seconds, paired comparable workload |
| Disposition | PASS/FAIL/PARTIAL/NOT RUN/UNAVAILABLE, reviewer, next action, rollback/quarantine |

Add new rows; never retroactively change historic observations into an unobserved result.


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


## Verified CI on PR #160 HEAD `8f8eeb0c7c49699ae9830cf9aa96434c3aac1a6d` — 2026-12-12

[Run 48981759721](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721) (pull_request, attempt 1, exact run head `8f8eeb0c7c49699ae9830cf9aa96434c3aac1a6d`) completed SUCCESS at 13:56:29 UTC. [Windows job 150656031728](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031728), windows-2025-vs2026, 13:48:45–13:56:28 UTC, **463s SUCCESS**; [Linux job 150656031803](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031803), ubuntu-latest, 13:48:43–13:48:47 UTC, **4s SUCCESS**, 98/98 Python source tests, test runtime **0.123s**. Runner seconds **467**; parallel critical-path **463s**; workflow wall 468s (13:48:41–13:56:29); queue excluded. Previous 48981279044 E0603 is no longer present.

Raw Windows job-log PASS markers: `production_stdio.hardlink_rejection`, `external_hardlink_rejection`, `new_rw_inventory_rejection`, `partial_grant_rollback`, `worker_digest_rejection`, `model_digest_rejection`, `precancel_rejection`, `build_rejection`, `scope_exit`, `result`, `acl_known_target_readback`. Native pinned upstream, Win32 ACL code, synthetic DRMF fixture worker and fixed real GGUF worker **compiled** under Rust 1.100.1. The downloaded fixture model size and SHA256 were checked (1,185,376 bytes; `047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b`). No real-model worker executed. The protected positive exchange used the **synthetic** worker.

Scope of negatives: external same-volume hardlink was pre-existing during capture; new RW entry was created after snapshot and rejected at `arm()` before grants. Actual post-grant newly-created entry, concurrent rename/alias races and crash during restore were **NOT RUN**. Partial-grant fault after first real grant restored the captured known objects, but full inheritance/descendant coverage and all failure paths are not proven. Independent SDDL readback covers four persistent known targets; separate PowerShell no-op ACL probe showed root `exact_equal=False` after Set-Acl, indicating descriptor auto-inheritance behavior. Script explicitly emits `production_stdio.acl_rollback=not_run`; stage retained/quarantinable. No gate-status promotion.

| Gate | State after this run | Missing evidence |
|---|---|---|
| Rust Windows ABI / compile | PASS for tested candidate | No release ABI claim |
| Native identity negative cases | PARTIAL | Concurrent mutations, post-grant changes, arbitrary DLL inventory |
| SEC-01 | PARTIAL | Full exact DACL/inheritance rollback under all faults, exact SID attribution and independent scope matrix |
| Production DRMF synthetic fixture | PARTIAL PASS | Malformed/truncated/cancel during real decode |
| Real protected GGUF inference | NOT RUN | Actual AppContainer decode, generated tokens/cancel/load/unload |
| TRUST-01 | PARTIAL | Authenticated issuer, policy/signature/revocation/SBOM/all DLLs, one-use native permit |
| Independent R1 release acceptance | BLOCKED | Full gates on same source, independent reviewer and owner decision |

Evidence source: direct GitHub run metadata, job listings/steps and both actual raw job logs. Not a release decision. PR #154 and PR #160 remain Draft, main/base unchanged at observation.

## B01 / B02 candidate — required evidence

- B01 derives the binary package SID independently from the validated AppContainer profile name. The pre-grant snapshot rejects an existing effective allow ACE for that SID. Immediately before spawn, every captured target must contain an effective allow ACE for the exact SID. The suspended-token SID and zero-capabilities checks still apply. The Windows unit covers a different package SID, All Application Packages, deny and inherit-only ACEs, zero masks and truncated input. Per-target rights and ancestor ACL review remain separate SEC-01 requirements.
- B02 explicitly restores after a partial grant error and after Job quiescence. It restores changed descriptors on retained handles, avoids writing unchanged descriptors, checks DACL bytes and all tracked DACL control flags, and aborts on unresolved inventory, identity or readback. The disposable acceptance stage includes a nested RW directory and file. Independent PowerShell readback compares the complete staged inventory and SDDL, including the stage root, before and after the acceptance host runs.
- Require Windows evidence for the SID unit and `r1.acl.exact_profile_sid=pass`, `production_stdio.partial_grant_rollback=pass`, `production_stdio.acl_recursive_inventory_readback=pass`, and the protected synthetic exchange. Post-grant new objects, restore-time faults, concurrent mutators and full rollback are outside this run's coverage. **SEC-01 PARTIAL, full rollback NOT RUN, Release BLOCKED.**

## First Console G3 integration · 2026-12-13

The integration branch combines [R1 #160](https://github.com/dreamkinRU/drmLLMstudio/commit/0b86f072bc596eab8e4994191ae1e2a4dab0d9d8) and [cancellation #158](https://github.com/dreamkinRU/drmLLMstudio/commit/28261fbf099d75f1572da92cd238ce960af7336b) on [cached main](https://github.com/dreamkinRU/drmLLMstudio/commit/9d89b86f763e9ccf07ff87e7e7068ccf7675f974). The [R1 Windows log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244258) and [Linux regressions](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244607) describe the source PR only. Its exact SID check covered seven targets. Partial-grant rollback and recursive inventory readback passed. **Full rollback NOT RUN, real GGUF inference NOT RUN, authenticated release permit missing. SEC-01 and TRUST-01 PARTIAL. CHAT-06 and release BLOCKED.**

The [source WebView test](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48982589470/job/150658684917) covers denial only. Linux workspace tests on the combined sources exercise queue saturation, cancellation during flush, wrong ID, duplicate intent and late failure. Revalidate on the Draft head and its GitHub test merge. Attach run and job links to the Draft before acceptance.


## G2-01 candidate — per-scenario independent ACL readback

PR #164: separate CI fixture host invocation for each of nine existing scenarios; compare the original persistent stage inventory and exact SDDL after each successful host exit, before the next scenario. Retain quarantine and full rollback NOT RUN marker. No production ACL changes. Windows execution and source regressions NOT RUN at publication; SEC-01/TRUST-01 PARTIAL, release BLOCKED. Post-grant new objects and crash recovery remain outside scope.


G2-01 source regression: [job 151095541352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49118938077/job/151095541352), head e47f936c, 97/98 passed (0.063s), teardown guard rejected Remove-Item used for environment cleanup. Replace with process environment API; retain guard unchanged. Windows and Final logs unavailable while running at observation. New candidate NOT RUN; SEC-01/TRUST-01 PARTIAL.


## Product First resident candidate v0.1.0 — separate local scope

See [resident candidate handoff](PRODUCT_RESIDENT_V010.md). This explicitly local, user-selected GGUF path does not change protected staged DRMF admission or establish a trusted release. New Windows and physical GPU evidence pending; existing R1 gates remain unchanged.


## PR #193 Portable-only candidate — 2026-12-19

At [starting HEAD 9eda381e](https://github.com/dreamkinRU/drmLLMstudio/commit/9eda381e8ae304dca1030a3baa711e0443d9c619), owner requested the local Product First Portable ZIP and one-click update instead of NSIS. See [candidate scope and acceptance limits](PRODUCT_RESIDENT_V010.md). No protected release permit, trust/ACL or native hardware evidence is added; R1 SEC-01/TRUST-01/CHAT-06 gates unchanged. Static IPC and packaging source checks are not Windows or update E2E acceptance. Draft and main preserved; owner release approval pending.


## PR #193 owner acceptance — local stream P0

[298a117a](https://github.com/dreamkinRU/drmLLMstudio/commit/298a117af29e62609594f1886ad93489e49a0a89) native Desktop CI [50390494460](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50390494460) and Portable artifact 17269660895 were green, but owner Windows 10 UI acceptance FAIL: selected GGUF and ready Core, native stream subscription blocked Send. Prior headless and browser-fixture results cannot prove native WebView events. Production capability omitted Tauri listen/unlisten. Fix scope is only main-window core event registration/cleanup, shared connector and retry, plus native WebView evidence. No frontend event emit, protected admission, AppContainer or release-trust changes. See [Product resident handoff](PRODUCT_RESIDENT_V010.md). Candidate version 0.1.1; Windows actual event evidence pending; physical RX 7800 XT acceptance remains open.


## Local Product First Portable 0.1.5 — PR #193

See [product candidate details and evidence](PRODUCT_RESIDENT_V010.md#product-first-015--per-turn-response-policy-and-native-placement-evidence). Response policy and placement diagnostics are confined to the local resident path. No protected release permit, AppContainer or ACL/admission changes; native and physical Qwen acceptance remain pending. Existing R1 gates remain unchanged.
