# R1 — нативный путь к закрытию и матрица независимой приёмки

Status: **BLOCKED**. Цель — верифицировать защищённую цепь выпуска и запуска, без изменения требований SEC-01/TRUST-01/CHAT-06. Следовать [handoff](R1_AGENT_HANDOFF.md) и [evidence ledger](R1_EVIDENCE_LEDGER.md).

## Зависимости и границы

```text
authenticated host policy/key + release signature / revocations + SBOM + DLL inventory
    ↓ trusted issuance (no caller-supplied digest-as-authorization)
VerifiedRelease → exclusive staging + pinned open File IDs → VerifiedStaging
    ↓ exact SID + DACL snapshot *before* grants
one-use LaunchPermit (consume-once, no Clone) → suspended token/Job verified
    ↓ protected spawn; no fallback/no inherited environment/network capabilities
DRMF v2 handshake/generation/cancel/terminal → real, pinned GGUF inference
    ↓ ALL Job processes exited/reaped; verified closed pipes
DACL restore+readback exact original objects/inheritance → release profile/stage
    ↓ independent raw evidence, source SHA and owner scope approval
Release-ready decision (never inferred from unit PASS)
```

## Implementation sequence and independent cases

| Order | Work product | PASS criterion | Negative / failure injection |
|---|---|---|---|
| 1 | Rust toolchain check on Windows pinned upstream | `cargo +1.90.0 check` and `cargo test` with `--locked`, exact source SHA and raw logs | ABI, symbol, lifetime, null handling, missing features, bad path |
| 2 | Native file identity | real `GetFileInformationByHandleEx(FileIdInfo)`, final path, DOS/UNC policy, worker/model/ALL DLL digest, directory ancestry pins retained through launch/teardown | file replacement/hardlink, ancestor junction, alias/case changes, new RO DLL, racing writers |
| 3 | Native release authorization | external authenticated key/policy, release signature and expiry, revocation freshness, SBOM/dll inventory, build/source binding; trusted constructor only; one-use `LaunchPermit` | forged manifest, wrong commit/build, stale/invalid revocation, altered/unsigned DLL, replay/duplicate |
| 4 | Native ACL transaction | exact AppContainer SID; all existing descendants snapshot before `build_state` grant; compare physical object identity and restored DACL/flags after Job scope | partial grant error, inherited ACE, new RW object, rename, missing handle, concurrent user writes, restore fails → quarantine |
| 5 | Job + token safety | suspended process token: TokenIsAppContainer=1, exact SID, capabilities=0; assigned *owned* Job before ResumeThread; active process count 0 before restore | spawn failure, OOM, child/descendant escape, cancel race, panic, blocked IO, timeout; no system process kill |
| 6 | Production DRMF v2 | verified production worker actually spawned; Hello/HelloAck exact build, Generate, Text, Terminal watermark, cancellation, full EOF, scope exit | malformed length/header, duplicate frames, bad build, wrong generation, truncated streams, protocol error, hung worker |
| 7 | Actual GGUF inference | worker loads pinned reference GGUF and produces genuine generated tokens under protected AppContainer, captures backend/cold/warm metrics | corrupt model, swapped model, over-limit tokens, OOM, cancel during generation, unload |
| 8 | Independent acceptance | independent reviewer reproduces cases on **same source commit**; immutable run/job/log IDs, exact model/worker hashes, environment and duration; owner release scope approved | reviewer missing, stale run, tests skipped/paths filters, mismatched source SHA → NOT ACCEPTED |

Each stage is blocked if a mandatory earlier gate is not passed. A CI workflow with `paths:` filters may **not run** on a documentation-only change; absence of a run is `NOT RUN`, never success. Avoid new broad Windows ACL grants, unpinned software downloads or lowering gates.

## Critical review of current offline native candidate (not yet a validated implementation)

- Upstream `build_state` performs recursive pathname-based DACL mutations. A separate `NativeAclTransaction` snapshots specific objects, but coverage of inheritance, concurrent creation and every failure path is unproven. In particular, if capture succeeds and `build_state` fails, the transaction destructor must reliably restore or abort/quarantine; perform native failure injection to prove it.
- `native_file_identity.rs` checks path-vs-held-handle and inventory; a holding handle is not an immutable directory snapshot. All reparse, hardlink, rename and handle share semantics require Windows test.
- `native_release_boundary.rs` contains types only, **no trusted constructor or connection to actual launcher**, so `LaunchPermit` must not be reported PASS.
- `drm-stdio-fixture-worker.rs` emits fixed test text and may claim Cancel capability without implementing post-Generate cancellation. It is not inference.
- Existing `prepare_native_fixture.py` appends modules/dependencies to the upstream checkout. Candidate `prepare_production_stdio_fixture.py` injects additional modules through text anchors and must be applied only when exact upstream pin, previous source transform, Git blob and empty output paths have been independently verified.
- A successful `cargo check` is necessary, **not sufficient** for native AppContainer, DACL, inference or E2E acceptance. Refuse to execute an unreviewed runner to get a green checkbox.

## Reproducible Windows verification, after controlled test publication

1. Create a disposable test branch from the current verified head (not main/base), preserving PR #154 Draft. Apply only reviewed source files from a SHA256-checked archive; inspect complete diff; avoid conflict/merge by stale base. Use `expected_sha`, `force=false`.
2. Collect exact original tree and upstream pin; compile via Windows runner with pinned toolchain and lockfiles. If compile fails, use the actual job log and correct confirmed source/type errors. Do not mask failures with an overbroad fallback.
3. Build dedicated disposable fixture with exact worker/model digest; implement and validate explicit opt-in for real ACL mutation in hosted disposable runner; never use developer's host with privileges.
4. Run trust negative tests, then file identity and ACL fault injection, then DRMF and actual inference. Capture before/after ACL on every modified object and exact profile SID. Abort/quarantine on unresolved restore or drift.
5. Check full owned Job emptiness and profile deletion after DACL restoration. Review missing CI cases, fingerprints and time per job. Link exact GitHub run/job/log pages.
6. Update ledger with independent PASS/FAIL including source commit; do not close SEC-01, TRUST-01, G2/G3 or release gate unless all required cases pass. Owner release authorization remains separate.

## Time is the primary engineering metric

Record `critical_path_seconds` and `runner_seconds` independently; include queue wait separately. Baseline on published HEAD: critical path 418.534 s and runners 1602.924 s. Historical previous HEAD: 171.461 s, 661.019 s. New Windows evidence must be compared only if exact workload and runner image are comparable; include all relevant jobs (not just fastest). Python suite median R1.11 0.975463 s is a **different workload**, not a CI speedup.

## Status at handoff

| Requirement | State |
|---|---|
| Local Python checks / synthetic source-invariants | 89/89 PASS (offline R1.11) |
| Verified native Rust ABI/build | UNAVAILABLE in local environment; Windows CI NOT RUN for candidate |
| Native policy/one-use permit | NOT IMPLEMENTED |
| Native DACL rollback/ownership proof | NOT RUN |
| Protected DRMF + real GGUF | NOT RUN |
| Independent evidence and release | BLOCKED |

An agent must **not** close R1 merely because all source-level tests pass. Document additional implementation and runtime evidence with exact commit, job IDs, logs and reviewer before changing status.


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


## Current native acceptance checkpoint — CI 48981759721

Exact [PR #160](https://github.com/dreamkinRU/drmLLMstudio/pull/160) source `8f8eeb0c7c49699ae9830cf9aa96434c3aac1a6d`. [Run 48981759721](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721): [Windows 150656031728](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031728) SUCCESS 463s, [Linux 150656031803](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48981759721/job/150656031803) SUCCESS 98/98 in 0.123s, job 4s. Runner sum 467s; critical-path window 463s; queue excluded. The candidate compiles with pinned Rust 1.100.1. Earlier E0603 corrected.

**New independently observed negatives:** external NTFS hardlink to a separate disposable same-volume target denied; RW entry created *after capture, before arm* denied; injected partial grant rollback, digest negatives, precancel, wrong build and known-target SDDL readback PASS. The synthetic protected DRMF transport PASS is not real GGUF inference; the real GGUF worker only compiled. A separate no-op Set-Acl probe produced root inheritance control drift. Full `production_stdio.acl_rollback=not_run` remains the authoritative coverage marker. Do not equate exact readback on selected known objects with a complete SEC-01 proof.

Remaining mandatory work, in dependency order: (1) exact SID, exhaustive transitive ACL/ancestor and newly-created post-grant inventory; restore fault/panic/rename/concurrency, fail-closed quarantine on a disposable hosted runner; (2) authenticated host policy/key anchor, source/build signatures, revocation freshness and complete DLL/SBOM inventory; non-constructible-to-untrusted-callers consume-once LaunchPermit wired into native launcher; (3) actual protected fixed GGUF CPU decode with cancellation during Generate, bounded termination, malformed protocol, negative corruption and genuine load/unload metrics; (4) independent same-revision evidence and owner release decision. The code at this SHA does not implement a trusted issuer; do not manufacture a permit from caller-supplied digests. **Release BLOCKED.**

## First Console G3 integration · 2026-12-13

The integration branch combines [R1 #160](https://github.com/dreamkinRU/drmLLMstudio/commit/0b86f072bc596eab8e4994191ae1e2a4dab0d9d8) and [cancellation #158](https://github.com/dreamkinRU/drmLLMstudio/commit/28261fbf099d75f1572da92cd238ce960af7336b) on [cached main](https://github.com/dreamkinRU/drmLLMstudio/commit/9d89b86f763e9ccf07ff87e7e7068ccf7675f974). The [R1 Windows log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244258) and [Linux regressions](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49003723608/job/150726244607) describe the source PR only. Its exact SID check covered seven targets. Partial-grant rollback and recursive inventory readback passed. **Full rollback NOT RUN, real GGUF inference NOT RUN, authenticated release permit missing. SEC-01 and TRUST-01 PARTIAL. CHAT-06 and release BLOCKED.**

Recheck R1, the sandbox fixture, the Windows desktop self-check and the isolated WebView denial probe on the integrated tree, in addition to the nine Final gates. Use shared download caches only for R1 and the instrumented WebView. Never promote the instrumented build to a desktop artifact. Keep post-grant mutations, fault-injected restoration, permit validation and protected real inference open.


## G2-01 candidate — per-scenario independent ACL readback

PR #164: separate CI fixture host invocation for each of nine existing scenarios; compare the original persistent stage inventory and exact SDDL after each successful host exit, before the next scenario. Retain quarantine and full rollback NOT RUN marker. No production ACL changes. Windows execution and source regressions NOT RUN at publication; SEC-01/TRUST-01 PARTIAL, release BLOCKED. Post-grant new objects and crash recovery remain outside scope.


G2-01 source regression: [job 151095541352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/49118938077/job/151095541352), head e47f936c, 97/98 passed (0.063s), teardown guard rejected Remove-Item used for environment cleanup. Replace with process environment API; retain guard unchanged. Windows and Final logs unavailable while running at observation. New candidate NOT RUN; SEC-01/TRUST-01 PARTIAL.


## Product First resident candidate v0.1.0 — separate local scope

See [resident candidate handoff](PRODUCT_RESIDENT_V010.md). This explicitly local, user-selected GGUF path does not change protected staged DRMF admission or establish a trusted release. New Windows and physical GPU evidence pending; existing R1 gates remain unchanged.


## Local Product First Portable 0.1.5 — PR #193

See [product candidate details and evidence](PRODUCT_RESIDENT_V010.md#product-first-015--per-turn-response-policy-and-native-placement-evidence). Response policy and placement diagnostics are confined to the local resident path. No protected release permit, AppContainer or ACL/admission changes; native and physical Qwen acceptance remain pending. Existing R1 gates remain unchanged.
