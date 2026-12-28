# Release diff v0.1.29 → v0.1.34

- **Generated:** 2026-12-28T11:20:38.249000Z
- **Compare:** [GitHub compare](https://github.com/dreamkinRU/drmLLMstudio/compare/v0.1.29...v0.1.34)
- **Base:** `184852fc24345271abf75d9687f472c2d0d189a2`
- **Head:** `88aa269b9d1a0f9d98d7e6282315a9a4af596af7`

Status: **ahead**; commits: **35**; files: **18**; additions: **222**; deletions: **35**.

## Versions

| File | From | To |
| --- | --- | --- |
| `apps/desktop/src-tauri/tauri.conf.json` | 0.1.29 | 0.1.34 |

## Pull requests

| PR | Commit count | Commit titles |
| --- | ---: | --- |
| [#434](https://github.com/dreamkinRU/drmLLMstudio/pull/434) | 1 | Merge pull request #434 from dreamkinRU/vibe/fix-updater-download-timeout-eafe10 |
| [#435](https://github.com/dreamkinRU/drmLLMstudio/pull/435) | 1 | Merge pull request #435 from dreamkinRU/lead/v0130 |
| [#436](https://github.com/dreamkinRU/drmLLMstudio/pull/436) | 1 | Merge pull request #436 from dreamkinRU/vibe/s8-overview-skins-eafe10 |
| [#437](https://github.com/dreamkinRU/drmLLMstudio/pull/437) | 1 | Merge pull request #437 from dreamkinRU/lead/v0131 |
| [#438](https://github.com/dreamkinRU/drmLLMstudio/pull/438) | 1 | Merge pull request #438 from dreamkinRU/vibe/fix-runtime-stuck-flags-eafe10 |
| [#439](https://github.com/dreamkinRU/drmLLMstudio/pull/439) | 1 | Merge pull request #439 from dreamkinRU/lead/v0132 |
| [#440](https://github.com/dreamkinRU/drmLLMstudio/pull/440) | 1 | Merge pull request #440 from dreamkinRU/vibe/stable-modular-runtime-eafe10 |
| [#441](https://github.com/dreamkinRU/drmLLMstudio/pull/441) | 1 | Merge pull request #441 from dreamkinRU/lead/v0133 |
| [#442](https://github.com/dreamkinRU/drmLLMstudio/pull/442) | 1 | Merge pull request #442 from dreamkinRU/vibe/fix-worker-cache-dlls-eafe10 |
| [#443](https://github.com/dreamkinRU/drmLLMstudio/pull/443) | 1 | Merge pull request #443 from dreamkinRU/vibe/fix-portable-artifact-dlls-eafe10 |
| [#444](https://github.com/dreamkinRU/drmLLMstudio/pull/444) | 1 | Merge pull request #444 from dreamkinRU/vibe/fix-modular-release-check-eafe10 |
| [#445](https://github.com/dreamkinRU/drmLLMstudio/pull/445) | 1 | Merge pull request #445 from dreamkinRU/lead/v0134 |

## Changed files

| File | Status | Additions | Deletions |
| --- | --- | ---: | ---: |
| `.github/workflows/desktop-candidate.yml` | modified | 38 | 9 |
| `apps/desktop/scripts/test_portable_update.ps1` | modified | 1 | 1 |
| `apps/desktop/src-tauri/src/commands.rs` | modified | 8 | 0 |
| `apps/desktop/src-tauri/src/local_inference.rs` | modified | 11 | 0 |
| `apps/desktop/src-tauri/src/portable_update.ps1` | modified | 42 | 16 |
| `apps/desktop/src-tauri/src/portable_update.rs` | modified | 28 | 2 |
| `apps/desktop/src-tauri/tauri.conf.json` | modified | 1 | 1 |
| `apps/desktop/src/StudioApp.tsx` | modified | 3 | 0 |
| `apps/desktop/src/adapters/native-services.ts` | modified | 2 | 2 |
| `apps/desktop/src/adapters/updater.ts` | modified | 5 | 0 |
| `apps/desktop/src/hooks/useChat.ts` | modified | 11 | 3 |
| `apps/desktop/src/services.ts` | modified | 1 | 0 |
| `apps/desktop/src/style.css` | modified | 1 | 1 |
| `docs/releases/v0.1.30.md` | added | 14 | 0 |
| `docs/releases/v0.1.31.md` | added | 13 | 0 |
| `docs/releases/v0.1.32.md` | added | 14 | 0 |
| `docs/releases/v0.1.33.md` | added | 16 | 0 |
| `docs/releases/v0.1.34.md` | added | 13 | 0 |

## Release notes

- `docs/releases/v0.1.30.md`
- `docs/releases/v0.1.31.md`
- `docs/releases/v0.1.32.md`
- `docs/releases/v0.1.33.md`
- `docs/releases/v0.1.34.md`

## Commits without explicit PR reference

- `f857a86164def23f11f1395107571fdc6ed7d1ff` fix(updater): retry downloads with 900s budget — WinPS 5.1 TimeoutSec caps the whole request body, slow links hit 180s cap
- `204c256c6605f05e0734885c312c506cb70ce684` release: v0.1.30 — updater download timeout fix
- `305ceaf3c6c3a98a49a990e4cd9e43cd4f668081` feat(desktop): skin gallery with instant-apply cards on Центр управления overview
- `077679eccc820036d1a5d6534ba177f5de9c97cc` release: v0.1.31 — skin gallery on dashboard overview
- `a62469a64a527d1cfde55bdfe81f2ad03007b7e2` fix(desktop): never brick runtime admission after update — watchdog clears stopping/updating if app.exit did not complete
- `5852d1242efcde9ddce6a35a0f0cbb61a627b92d` fix(desktop): use spawn_blocking+thread::sleep for the update watchdog (tauri async_runtime has no sleep in pinned 2.8.5)
- `b41cee2b3fab3a3ae9cad79a627d4ee15ebf0b65` release: v0.1.32 — runtime admission recovery after update
- `09198bcb20e66c25abcfae1fb163d364b275ffbf` feat(release): stable ships modular runtime (shared ggml/llama dlls via LLAMA_BUILD_SHARED_LIBS=1); live update progress events; channel detection by embedded tag
- `ecd641251ab81f82820b5631e0a2060aba07a2ad` fix(ci): build shared-link worker in dedicated C:/drm-vk-modular-target so the cached static cmake tree is not reused
- `7005259c765f11dd19139576a024633ecbc16931` fix(ci): locate shared runtime dlls recursively (cmake crate builds in OUT_DIR/build, not OUT_DIR/bin)
- `5200b629f9d9547664999c6cf19dd55ba03a3cf0` fix(ci): copy runtime dlls next to the worker in the Portable acceptance folder (dynamic link)
- `150d5832b5ca7d5c7f937cf24081cf5b60d74922` fix(updater): shader pack is optional — enforce completeness on the six runtime dlls only
- `2c841da97fb07d498ac51cdf73eac4a31a9528d2` release: v0.1.33 — modular runtime in Stable + live update progress
- `3901e75c309e72579b57152960e9518c2521a324` fix(ci): flatten modular runtime dlls into release/ after worker build; worker cache v4 stores exe + *.dll
- `2d38b7dd82627b417c919c8512d3a12b580d177e` fix(ci): include modular runtime dlls in the drmLLMstudio-Portable upload artifact
- `b46cbf8c68b48c86ddf9e3ff8e54a126e032e5d6` fix(updater): 'Incomplete modular release' check must use the six runtime dlls, not the optional shader pack
- `9852688b7f336e8f1b03612e745bf7c7a7133efa` test(updater): modular channel expectations after optional shader pack — removedFiles=1 (stale pack), reusedFiles=8
- `3c708b9d7b9241e9bebfab55b281dbaa27747687` fix(updater): manifest hash count must match PortableNames + dll modules (pack optional)
- `cfb90048ccda5e402ea7a4b3a26507c24737ddab` fix(updater): compare manifest hashes against inventory only (pack may be manifest-only)
- `34cd700cb329275cff4e306d522018e2f1c9bf61` test(updater): reusedFiles stays 9 — the staged manifest also reuses the optional shader pack
- `85ac6b2c73cd95ecd4a47df8a79236ef701d94ab` fix(updater): manifest hashes = PortableNames minus SHA256SUMS plus dll modules
- `aa504751e07bd9c1170b1ea08f032c5c09d50ee6` fix(updater): manifest count check tolerates optional pack entry present in manifest
- `d49c7edf53a04446f7639673ef23638c9cf24590` release: v0.1.34 — updater modular-release check fix
