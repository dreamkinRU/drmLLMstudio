# Build cache knowledge base — agent handoff

## Observed baseline (2026-12-20)
Production [50581739694](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50581739694), desktop job 156076197905: 0 Cargo Downloaded lines, 13 Compiling lines, sccache 100%, native step 8.42 s. Earlier observations: 298 Compiling lines and native cold build 481 s (Production 50578426710). These are historical observations, not a guarantee of identical workloads. Fast 50581739725 failed because root Cargo.lock required updating under --locked.

## Rules for agents
- Preserve existing caches; do not delete or globally bump cache namespaces for unrelated edits.
- Separate registry downloads, incremental target, compiler cache, compact tools and exact executable caches.
- Exact worker/EXE reuse must cover all effective build inputs, toolchain, runner image, flags and native dependencies. Never use broad fallback for executable caches.
- Incremental target fallback may cross lockfile changes only within compatible runner/toolchain/build configuration; Cargo must revalidate fingerprints and build with --locked.
- Native and compact tool keys should depend on their actual build configuration rather than unrelated workflow edits. Extract configuration before removing workflow hashes; validate cold and warm runs.
- Record run ID, commit, job duration, step duration, Downloaded and Compiling counts, cache restore keys, sccache hits/misses and product acceptance. A cache hit alone is not proof of no recompilation.
- Allow a successful run to finish cache saves before pushing another change. Never claim GPU acceptance from a CPU-only runner.
- Synchronize root and desktop lockfiles using Cargo when dependency features change. Do not remove --locked or suppress warnings.
- Fast and Production only. Preserve Draft PR and main; use CAS without force. In-app EXE update only; retain required technical update payload, no extra user archive or NSIS.

## Pending
Native/compact key isolation, compatible desktop target fallback, root lock repair and fresh Fast/Production acceptance are not yet verified.

## Native Freeze implementation
Worker v3 and compact v2 keys use SHA-256 of the relevant workflow step bodies (including flags and SDK pin), via `.github/ci/native-cache-identity.py`, plus actual source/tool inputs. Unrelated workflow edits no longer invalidate these exact keys. One initial namespace miss is expected; existing incremental native target keys and old caches remain intact. CI verification pending.

## Native Freeze first CI
Production 50582402071 passed; log counts: 0 Downloaded, 13 Compiling. Fast 50582402013 failed because root Cargo.lock was stale. Removed orphan windows-sys 0.61.2 and windows-link 0.2.1 left after termcolor/winapi-util removal. No dependency upgrades, no cache deletion. Locked CI verification pending.

## Desktop compatible target fallback
Fast 50582825791 and Production 50582825772 passed. Production job 156079537426: zero downloads, 296 Compiling lines, 373 sccache hits, 100% hit rate; exact Worker v3 restored. Desktop target missed because both keys included changed root Cargo.lock. Added runner-image and Rust-version scoped fallback only for incremental target; Cargo validates fingerprints. Exact executable cache remains unchanged. New CI acceptance pending.

## EXE Freeze
Production 50583528918 and Fast 50583528905 passed. Desktop target and native worker restored, 0 downloads, 11 local Compiling lines vs 296, sccache 100%. EXE v2 hashes selected build configuration steps, actual staged worker bytes, native configuration, source and tool inputs, without full workflow hash. No executable fallback. Old caches retained; first v2 miss expected. Fresh CI and unrelated-edit reuse verification pending.

## Verified zero-recompile acceptance (2026-12-20)
Commit `4727493318db612e1b4b92251f1ab87cb4480175` changed only a packaging comment. Fast 50584412713 and Production 50584412715 succeeded. [Desktop log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50584412715/job/156084408002): zero `Downloaded ` and zero `Compiling ` lines; npm, Rust, Cargo, desktop target, exact worker v3, exact desktop EXE v2 and reference GGUF restored. Desktop target fallback was restored and a new target key saved. Exact EXE and worker survived the unrelated workflow edit. This verifies warm reuse, not zero compilation after actual source changes. Publish was skipped; physical GPU acceptance remains separate. Resume product work; preserve cache identities and do not repeat packaging-only probes without a regression.

## Fast Core cache regression
Run 50584721600, job 156085353131: user reported recompilation after documentation-only commit. Job log unavailable while running (404 BlobNotFound). Workflow inspection confirmed revision-only target key includes github.sha and had no restore prefix. Retain existing key namespace and add same runner/toolchain/ref fallback; Cargo revalidates fingerprints with --locked. Fetch offline first. Production-only zero compilation is not whole-CI acceptance. Verify Fast and Production logs separately; exact counts pending.

## Fast Core warm-cache evidence
Fast 50584911285 Core job 156085967785: compatible target HIT, zero Cargo downloads, eight local drm crates compiled in test profile (7.39s); no external dependency compilation. Engineering failed on obsolete exact-revision assertion. Production 50584911243 desktop job 156085972916: zero Compiling and Downloaded, exact worker and desktop EXE HIT. Core primary key now hashes build inputs instead of revision; existing fallback retained. Cargo fingerprint validation remains mandatory. Exact-key reuse and local crate freshness still require verification; no zero-compile claim for Fast.

## Verified Fast and Production (4f51d114)
Fast 50585174644: all three jobs passed; Core 156086748594 restored the previous revision-key target via fallback, zero Downloaded, eight local Compiling lines. Production 50585174641: desktop 156086748747 passed with zero Downloaded and Compiling, exact worker and desktop EXE v2 hits. Publish skipped. The exact reason for local test-profile invalidation is not present in the existing log. Enable Cargo fingerprint info for workspace tests to distinguish source timestamps from changed dependencies or flags. Do not falsify source timestamps or bypass Cargo validation. Keep all existing tests.

## Fingerprint diagnosis and exact source timestamp restoration
Fast 50585429847 Core 156087521088 passed with eight local Compiling and zero Downloaded. Fingerprint log reports ChangedFile with newer checkout mtime than cached dep-lib reference for contracts, llm, platform, resources, runtime; policy, storage, composition follow stale dependency fingerprints. Production 50585429866 passed with zero Compiling/Downloaded. Introduce exact-cache-only restoration of original source timestamps, recorded after successful checks and guarded by SHA256 equality for every tracked Core input. Fallback caches never restore timestamps. No test bypass; Cargo still validates. First run seeds manifest; warm verification pending.


## Verified warm replay: Core and Production zero recompilation

On 2026-12-20, unchanged HEAD `53d0b212286bf3a1472cfd0652b26757f9af7012` was replayed. Fast run 50611907677, Core job 156171126256: PASS, zero Compiling and Downloaded lines, exact Core cache HIT, 52 content-verified source timestamps restored. Cargo profile durations 0.16s, 0.10s, 0.03s, 0.17s. Production run 50611907674, desktop job 156171131639: PASS, zero Compiling and Downloaded lines, exact Desktop target, Worker v3, Desktop EXE v2 and GGUF cache HIT. Browser and engineering passed; publish skipped. Previous cold-key attempt had 8 Fast and 11 Production Compiling lines. Preserve content verification before timestamp restoration; never restore timestamps for changed files or bypass Cargo validation. Zero recompilation applies to unchanged build inputs only. No further warm replay is required absent regression. Resume Product First.

## Owner-directed Fast Core exact main-read exception (Draft)

On 2026-12-22 the owner directed fixes for every listed blocker ([issue #6 directive](https://github.com/dreamkinRU/drmLLMstudio/issues/6#issuecomment-7962514835)). This is engineering authorization for the Draft PR, not merge or release approval. A pull request first restores its own ref-scoped key. Only when that restore has no match may it restore `refs/heads/main` through a single exact key with the same runner image, Rust 1.85.0, source/content hash, workflow and environment inputs; the main restore has no `restore-keys`. Existing same-ref compatible fallback remains subject to Cargo fingerprint validation. Source timestamps are restored only for an exact ref or exact main HIT and only after the existing SHA256 content check.

Core publication is a separate successful step under the primary ref key. A PR that restored main still saves its own PR key, never the main key; failed runs do not publish the verified cache. No compile, test, smoke, Clippy, formatting or other gate is skipped. Native Worker and Desktop build steps are unchanged, but the `.github/ci/**` policy edits intentionally change Production cache hash inputs; final Production must be rerun and every cache MISS reported.

The first post-merge main run must reseed the new exact key before a matching PR can HIT it. A pre-merge exact main HIT for this new key is impossible: PR saves are ref-scoped and main does not yet contain the new workflow/environment hash. Acceptance therefore requires a separately owner-approved two-stage sequence: merge after green checks, main warmup, then an independent verification PR. Until that sequence completes, exact main HIT remains NOT RUN.

The final diff updates `.github/ci/README.md`, `.github/ci/check_environment.py` and `.github/ci/environment.json` so the written policy and executable contract match the narrow exception. These files are Production hash inputs, so worker, compact-tools, native-target, Desktop-target and EXE cache identities intentionally change and require final Production evidence. `check_environment.py` now validates Core content-addressed keys and Desktop worker v3. Review correction: its first FAIL on both base and head was `core-candidate.yml`, not the Desktop drift stated in the old PR body; the stale Desktop worker-v1 assertion was an additional defect found by source inspection. Active regression coverage is `tools/engineering/test_g3_integration.py`, including policy/workflow synchronization.

Historical evidence only: [Fast 51127117502](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51127117502) passed on superseded head `ff16b32` with ref and exact-main MISS, 73 Compiling lines and a PR-key save. [Fast 51131115436](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51131115436) passed on `62f491e` through same-ref fallback `3fcded…` and saved exact PR key `a49883…`; its main restore was skipped, so it is not exact-main-HIT evidence. The initial [Production 51127117669](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51127117669) used a superseded `.github/ci/**` revision and is not final evidence. Final-head Fast/Production links and cache results are recorded in the PR body after the required runs.
