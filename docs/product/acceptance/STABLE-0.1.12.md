# Stable v0.1.12 — independent update and native acceptance matrix

Date: 2026-12-22 (Europe/Moscow). Product First v3, [Issue #260](https://github.com/dreamkinRU/drmLLMstudio/issues/260), session `stable012-mxxtb9p3-p1piuaym` (slot B).
Scope: documentation only. This is a review submission, not release approval or physical acceptance.

**Disposition: PARTIAL — published release integrity PASS, exact-SHA automated CI PASS, independent physical v0.1.12 acceptance NOT_RUN.** No new product failure independently reproduced. Preserve the published stable release; no new publication, merge, or changes to main. Native Qwen/skin gates remain open.

## 1. Identity and queue

- Pinned [main](https://github.com/dreamkinRU/drmLLMstudio/commit/6a915a75df8879a6cdbefca8bc7b184f952a146f): `6a915a75df8879a6cdbefca8bc7b184f952a146f` (merge #252), tree `85f0ddb8059330329382ca255aeb02f6c167a4e2`.
- Published [Stable v0.1.12](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.12): release ID 491830540, published 2026-12-21T20:41:59Z, non-draft, non-prerelease; [latest API](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest) confirms it is latest. Release target_commitish and [lightweight tag ref](https://api.github.com/repos/dreamkinRU/drmLLMstudio/git/ref/tags/v0.1.12) both resolve to `ed677debd4eea27bd9a3d338096808be324b22d0` ([source](https://github.com/dreamkinRU/drmLLMstudio/commit/ed677debd4eea27bd9a3d338096808be324b22d0)).
- [Exact compare](https://github.com/dreamkinRU/drmLLMstudio/compare/ed677debd4eea27bd9a3d338096808be324b22d0...6a915a75df8879a6cdbefca8bc7b184f952a146f): main is 11 commits ahead, 0 behind. Changes include chat presentation/model plan and contract/fixture coverage (#254/#255/#252); updater files and workflow not in the compare file list. Both [tag config](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/tauri.conf.json) and [main config](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/apps/desktop/src-tauri/tauri.conf.json) declare 0.1.12. **Same version string does not mean same binary or source SHA.**
- Board [#223](https://github.com/dreamkinRU/drmLLMstudio/issues/223#issuecomment-7927774463), [handoff #245 v5](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7927061915), and historical [#224](https://github.com/dreamkinRU/drmLLMstudio/issues/224) / [PR #227](https://github.com/dreamkinRU/drmLLMstudio/pull/227) reviewed. Ready queue included #224/#225/#226/#250/#259/#260; stale labels are not new work authorization. #226 has a separate WORKING; #259 has independent slot A. No overlap with their scope; no historical issue disposition changed. #260 was OPEN with no comments; [WORKING readback](https://github.com/dreamkinRU/drmLLMstudio/issues/260#issuecomment-7927861590) returned exactly this session. Comment claims are non-atomic.
- Historical #227 found stable-vs-same-version-Preview ordering/promotion defects in the v0.1.9 candidate; this report covers the v0.1.12 delta only, not a second review of #220.

## 2. Published release inventory — independently verified bytes

Source: [release metadata](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/v0.1.12); exactly four uploaded assets, all with declared SHA-256. No ZIP or installer is required for a normal update.

| Direct release asset | Asset ID | Bytes | Declared SHA-256 (also locally computed) | Download/hash |
|---|---:|---:|---|---|
| [drmLLMstudio.exe](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/drmLLMstudio.exe) | 917792982 | 11893248 | `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11` | PASS |
| [drm-stdio-local-worker.exe](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/drm-stdio-local-worker.exe) | 917792992 | 49883136 | `a4225b3793bf16864fdc453ecd093373f7f446e4a683bcec1aa5ee81e5ee3366` | PASS |
| [README.md](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/README.md) | 917792991 | 12770 | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | PASS |
| [SHA256SUMS.txt](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/SHA256SUMS.txt) | 917792993 | 255 | `3f98948dec1b7072e59bba31b0985d86140e6906c5681170b559535f3300b55f` | PASS |

New independent checks in this session:
1. Downloaded all four files directly from the exact published tag URLs using curl (HTTP 200 each); computed SHA-256 with sha256sum. Sizes and hashes match metadata above. The connector initially returned 404 for release-download URLs, but direct HTTPS succeeded; that was not a release failure.
2. Actual downloaded 255-byte SHA256SUMS.txt contains the three payload digests above. Ran `sha256sum -c SHA256SUMS.txt`: both EXEs and README all OK. Independently hashed the manifest itself against the release API digest.
3. Separately downloaded the tag's Production CI Portable ZIP [artifact 17478925473](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17478925473); ZIP SHA-256 locally computed `1c6e169b99264f7faba4ee2fc6573111f4c3bdd45a4cdcf31eca6ac8956fcb00` equals Actions metadata. Python zipfile/hashlib verified the size and SHA-256 of each member; all four actual Release assets compared **byte-identical** to corresponding ZIP members. No executable was run by this worker.

## 3. Exact-source automated CI evidence (new inspection)

GitHub Actions runs fetched by exact head SHA and push event; all four completed success, attempt 1. Links identify original CI evidence, not tests re-run locally.

| Source | Fast | Production |
|---|---|---|
| ed677debd4eea27bd9a3d338096808be324b22d0 (published) | [50893670194](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194) PASS | [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) PASS |
| 6a915a75df8879a6cdbefca8bc7b184f952a146f (current main) | [50901691466](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466) PASS | [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) PASS |

| Source | Engineering | Browser | Core / Windows | Production desktop | Publish | Preview publish / network update |
|---|---|---|---|---|---|---|
| Tag | [job 157096061187](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096061187) PASS | [job 157096061043](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096061043) PASS | [job 157096060575](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096060575) PASS | [job 157096059341](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157096059341) PASS | [job 157098592499](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098592499) PASS | [job 157098595408](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098595408) / [job 157098596338](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098596338) SKIPPED |
| Main | [job 157123533780](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123533780) PASS | [job 157123534313](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123534313) PASS | [job 157123534523](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123534523) PASS | [job 157123534191](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157123534191) PASS | [job 157125250352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125250352) PASS | [job 157125254515](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125254515) / [job 157125254307](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125254307) SKIPPED |

Artifacts (API metadata; expiration flag false at observation; only the tag Portable ZIP was independently downloaded):

| Run | Artifact ID | Name | Archive bytes | Declared archive digest | Expired |
|---|---|---|---:|---|---|
| [50901691466](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466) | [17482091138](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/artifacts/17482091138) | desktop-browser-6a915a75df8879a6cdbefca8bc7b184f952a146f | 763441 | `sha256:f18491ef28671f3ba85920a5a54f57a4d8ca4515e987d856fa59dfa0d11239e8` | no |
| [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) | [17481626174](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/artifacts/17481626174) | desktop-pe-observation | 917 | `sha256:2e7cbb7b683cc551f7ad8d938f221304c36a60b1fad7c743c1e18978221fa8fa` | no |
| [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) | [17480767747](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/artifacts/17480767747) | drmLLMstudio-Portable | 20117623 | `sha256:5380431596ee0580efabf0079fa416464a603312dac7b1f6b193b1aa44ffb027` | no |
| [50893670194](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194) | [17478161615](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/artifacts/17478161615) | desktop-browser-ed677debd4eea27bd9a3d338096808be324b22d0 | 763441 | `sha256:ecbd3cb45970a26237197a670162c60f71155bfd01e4dca3b86e211dc6269f94` | no |
| [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) | [17479170538](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17479170538) | desktop-pe-observation | 920 | `sha256:a31b71b2df2d206b591dcdbf0355380bb9d22ea28c457cba9c52a28cfd58e1bf` | no |
| [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) | [17478925473](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17478925473) | drmLLMstudio-Portable | 20117354 | `sha256:1c6e169b99264f7faba4ee2fc6573111f4c3bdd45a4cdcf31eca6ac8956fcb00` | no |

Raw logs of both desktop jobs reviewed. Hosted Microsoft Windows Server 2025, runner image win25-vs2026 / 20261213.340.1, Rust 1.100.1, Windows PowerShell 5.1 validation. Both logs show:
- mixed stable/Preview ordering, draft filtering, stable preference, explicit Preview choice and same-version promotion PASS;
- exact manual Preview selection, hash equality and automatic downgrade guard PASS;
- differential file staging, no worker download/replacement, rollback PASS;
- ZIP validation, partial-replacement rollback, successful replacement and user-data preservation PASS;
- `PASS installed_cpu_gguf=1 streaming_fragments=1 stop_ack=1 sqlite_reopen=1 generations=2 warm_model_reuse=1`; pinned reference GGUF 1,185,376 bytes, SHA-256 `047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b`. This is hosted CPU acceptance, not Windows 10/RX 7800 XT, Qwen3.8, or physical WebView2.
- Staging hash output and embedded build tag v0.1.12 PASS. Native worker CPU/Vulkan build step succeeded at tag, skipped at main (restored exact worker); no GPU execution proof.

**Main vs published binary:** tag desktop log emitted `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11`; main desktop log emitted `9c768f37fbaa4d6945ed97b47e23959a45b90f580d12fd6e448e38622eb2ada9`. Worker and README hashes match across both logs. Main publish log at 21:22:55Z says "Version already published; bump version for next update"; tag publish log at 20:41:59Z prints the release URL. Successful main publish job is an intentional no-op, not a new binary on Stable. Current release remains bound to tag SHA.

## 4. Updater evidence: v0.1.12 delta

Source reviewed at actual tag:
- [portable_update.ps1, L85–195](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L85-L195) validates exact asset URL, upload state/size, per-asset SHA-256, strict manifest consistency, sorts valid published semantic versions then stable before same-version Preview, numeric suffixes, and supports exact manual tag selection. Older version is blocked (automatic same-version Preview downgrade also blocked). A higher-version prerelease can sort above lower stable; do not describe the selector as stable-only. Observed [release list](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases?per_page=100) has v0.1.12 as highest valid published version and stable; no same/higher-version Preview observed.
- [Windows test script, L20–74](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/scripts/test_portable_update.ps1#L20-L74) contains mixed ordering, stable-to-Preview guard, manual same-version selection and same-version promotion fixtures. Both exact-SHA job logs explicitly PASS. Thus the #227 ordering/promotion blocker is verified fixed at automated fixture level; not a new live Preview-to-Stable execution.
- [portable_update.ps1, L99–116 and L157–195](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L99-L195) hashes existing files, downloads only changed data, validates downloaded manifest against API digests, stages complete verified inventory; exact matching inventory returns current and zero bytes.
- [portable_update.ps1, L198–274](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L198-L274) replaces only fixed package files that differ, rolls back backups, waits for original process, runs new EXE self-check and restarts. [Rust adapter](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.rs#L13-L20) embeds build tag and passes installed tag/current version to helper. [Windows fixture](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/scripts/test_portable_update.ps1#L82-L149) exercises partial rollback and differential staging with one changed desktop, worker/README reused; actual launch/restart of installed v0.1.11 -> v0.1.12 via UI is NOT_RUN independently.
- [UI presentation tests](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/tests/updates.test.mjs#L54-L64) check local HH:MM and exact embedded tag, unknown build label. Source tests and CI do not measure physical footer/clipping/dimensions. Native release identity is independently verified only for release bytes, not installed machine.

### Planned delta from v0.1.11 versus verified published v0.1.12

Prior SHA values are **declared** by [v0.1.11 release API](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/v0.1.11), not hashes of a user's installation. New values verified in §2.

| File | v0.1.11 declared SHA-256 | v0.1.12 verified SHA-256 | Expected action for pristine v0.1.11 |
|---|---|---|---|
| drmLLMstudio.exe | `d3a1a5b4792353496493c21f7c7e2c58c3aba4f322d575b8f99368d4fa101b81` | `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11` | download |
| drm-stdio-local-worker.exe | `c8c286c7d5069f788219aa53461d83ea6b880b10f91a0e4696ba0a0f4262f2a8` | `a4225b3793bf16864fdc453ecd093373f7f446e4a683bcec1aa5ee81e5ee3366` | download |
| README.md | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | reuse |
| SHA256SUMS.txt | `c4f4e9200d8615f039f48d31a22f709f8adc1efa1ecd3bd96321571bbf289011` | `3f98948dec1b7072e59bba31b0985d86140e6906c5681170b559535f3300b55f` | download |

Expected payload: both EXEs + manifest = **61,776,639 bytes** (2 payload downloads, 1 payload reused, manifest additional 255 bytes), not counting HTTP overhead. README reused. The worker changes across these versions, so do not claim no worker download for this real transition merely because the differential fixture passed. This is derived from actual published metadata, **not measured updater traffic**; installed local hashes may differ. The exact same v0.1.12 inventory would require zero bytes, conditional on actual local file identity.

| Gate | Evidence status | Qualification |
|---|---|---|
| Stable version/release selection and legacy #227 regression | PASS (source + CI fixture) | Live release inventory read; no local updater invocation |
| Published SHA-256/manifest integrity | PASS (independent direct downloads + CI artifact comparison) | All four files, exact release tag |
| Hash rejection/differential download/rollback | PASS (exact-SHA hosted Windows fixture) | Synthetic inventory, not live v0.1.11 -> v0.1.12 |
| Update check idempotence | PASS (fixture); real installed v0.1.12 NOT_RUN | Exact local hashes necessary |
| Automatic restart, actual installed version and post-update SQLite on physical PC | NOT_RUN | Owner reports button works; not independently observed |
| Network Preview update job for both exact SHAs | NOT_RUN (SKIPPED) | Old v0.1.9 network evidence cannot substitute |
| Hot update to v0.1.12, measured file counts/bytes | NOT_RUN | Expected delta above only |

## 5. Native/physical acceptance matrix

Physical baseline for all rows: **Windows 10 + WebView2 + AMD RX 7800 XT requested; no physical machine/runtime accessed by this worker.** Target published source `ed677debd4eea27bd9a3d338096808be324b22d0`, separately current main `6a915a75df8879a6cdbefca8bc7b184f952a146f`. Exact installed before/after hashes, Windows build, WebView2 version, driver/Vulkan runtime, model GGUF hash and settings are unavailable for physical v0.1.12; no row below is marked PASS or FAIL without execution.

| Physical scenario | v0.1.12 independent status | Evidence / missing measurement |
|---|---|---|
| Windows 10 WebView2 launch / real GGUF load, generate, Stop, history and restart | NOT_RUN | Hosted CPU fixture PASS in §3; capture native logs, OS/WebView2, model hash and SQLite identity before/after |
| RX 7800 XT Vulkan actual GGUF generation | NOT_RUN | Hosted build not Vulkan inference; capture backend/device/driver, model hash, prompt/generated token counts, VRAM and decode rate |
| Qwen3.8 final answer / reasoning budget and decode | NOT_RUN | [#259](https://github.com/dreamkinRU/drmLLMstudio/issues/259) separate P0 investigation; issue describes reported symptoms, not reproduced proof; identical model/settings/hardware required |
| Skin Apply while active, restore, no reload/session or Core restart/state loss | NOT_RUN | Browser success is not WebView2 under load; [#226](https://github.com/dreamkinRU/drmLLMstudio/issues/226) regression scope and [#250](https://github.com/dreamkinRU/drmLLMstudio/issues/250) product scope remain distinct; record theme before/after and state/process continuity |
| Physical hot/one-button update v0.1.11 -> v0.1.12 | NOT_RUN | Owner-reported button works ([handoff v5](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7927061915)); no raw network/restart log, pre/post installed executable hashes or exact hardware/runtime provided |
| Physical rollback/restart and user data/SQLite unchanged | NOT_RUN | Hosted fixtures PASS, live failure/recovery and DB before/after evidence absent |

Inherited context (not new PASS): [#224 owner decision](https://github.com/dreamkinRU/drmLLMstudio/issues/224#issuecomment-7910729356) reports historical physical Win10/RX 7800 XT PASS for prior v0.1.9 release, exact artifact SHA/raw logs not supplied. [#245 owner v0.1.11](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7924803506) reports one Vulkan0 generation on RX 7800 XT, qwen2 8.37 GiB, 27.62 t/s, 66/2048 tokens, VRAM 10.50/15.98 GiB, completed answer. Earlier empty/error turn unresolved and repeat stability NOT_RUN; neither this nor owner one-button report proves v0.1.12 or Qwen3.8. No new R1 protected-release acceptance is asserted; [R1 ledger](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/docs/engineering/R1_EVIDENCE_LEDGER.md) and [native plan](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/docs/engineering/R1_NATIVE_ACCEPTANCE_PLAN.md) retain their separate gates.

## 6. Handoff and limits

- No independently reproduced updater/product defect on exact v0.1.12. The unpublished main desktop hash difference is intentional release policy, not corruption. Do not repair or re-publish it in this report task.
- MASTER/owner should retain the report as independent release-byte and automated-evidence verification, not close outstanding physical gates. If later physical evidence is supplied, attach exact installed pre/post hashes, source SHA, OS/WebView2/GPU/runtime, model/telemetry, updater counts/bytes, restart and SQLite/theme state. No new heavyweight GUI suite is requested.
- No tests fabricated or newly run on Windows/Vulkan. No application rebuild for documentation-only scope. Existing CI observed, not repeated. Local checkout unavailable: git ls-remote over HTTPS failed certificate validation; no TLS verification bypass. Local whitespace check: staged the report alone in a disposable Git snapshot and ran `git diff --cached --check` (PASS); this is not a full checkout test. PR comparison/readback are the authoritative remote scope checks.
- Submit report-only Draft PR from pinned main and REVIEW with exact head SHA; no self-acceptance, no DONE, no merge/release/tag changes, force=false.
