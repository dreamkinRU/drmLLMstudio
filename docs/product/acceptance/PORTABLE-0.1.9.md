# Portable 0.1.9 · independent review of Preview 534

**CHANGES_REQUIRED for stable** · [#224](https://github.com/dreamkinRU/drmLLMstudio/issues/224) · 2026-12-21

[PR #220](https://github.com/dreamkinRU/drmLLMstudio/pull/220) is draft. [Comparison](https://github.com/dreamkinRU/drmLLMstudio/compare/690bdbb2c48558bf943064526e6171320ddb1fcd...38bc4272ca2ebc546419cc4d55c0b601aca29349) against main matches the PR list of 13 files. The [534 tag](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/preview-v0.1.9-534) resolves to 38bc4272ca2ebc546419cc4d55c0b601aca29349. [Stable v0.1.8](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.8) resolves to a6f21a9115a61a0ceebf1f35835bdefafd805c67.

## Release selection finding

The [mixed fixture](https://github.com/dreamkinRU/drmLLMstudio/blob/38bc4272ca2ebc546419cc4d55c0b601aca29349/apps/desktop/scripts/test_portable_update.ps1#L20-L36) explicitly expects Preview 10, Preview 9, then stable 0.1.9. [Prepare-Portable](https://github.com/dreamkinRU/drmLLMstudio/blob/38bc4272ca2ebc546419cc4d55c0b601aca29349/apps/desktop/src-tauri/src/portable_update.ps1#L120-L158) takes the first result for automatic checks. On publishing v0.1.9, a stable installation could therefore offer Preview 534 of the same version. Exact embedded tags make their EXEs different. Conversely, just moving stable to first place would classify it as run zero and reject promotion from Preview as older. Test both directions before stable. Keep explicit same-version Preview choice, hash equality, semantic downgrade prevention and numeric Preview ordering.

## Independently inspected GitHub evidence

| Check | Observation for this head |
| --- | --- |
| [Fast](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50762479823) | Attempt 1 success. Core/Windows, engineering and browser succeeded. |
| [Production](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50762479734) | Attempt 1 success. Desktop, publish_preview and accept_preview_update succeeded. Stable publish skipped. A qualifying push to main can publish automatically. |
| [Desktop logs](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50762479734/job/156645088742) | Windows 2025 VS2026, worker cache hit. PowerShell sorting, manual selection, hashes, rollback and downgrade tests passed. 16 native tests passed. CPU GGUF, two generations, stream, Stop acknowledgement, SQLite reopen, resident reuse and embedded tag passed. |
| [Network log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50762479734/job/156646959869) | 0.1.8 files → 534. Two downloaded files, 11,982,049 bytes, one reused. Worker unchanged, sentinel preserved, restart path, self-check, exact tag and zero-byte repeat check passed. |

The [workflow](https://github.com/dreamkinRU/drmLLMstudio/blob/38bc4272ca2ebc546419cc4d55c0b601aca29349/.github/workflows/desktop-candidate.yml) sources the candidate script, removes README and SHA256SUMS, and substitutes an exited cmd process for the old GUI. The sentinel is a text file. This does not exercise the [old embedded selector](https://github.com/dreamkinRU/drmLLMstudio/blob/a6f21a9115a61a0ceebf1f35835bdefafd805c67/apps/desktop/src-tauri/src/portable_update.ps1) which considers only prereleases, or prove continuity of a real conversation across a GUI restart.

## Payload and UI

[CI archive](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50762479734/artifacts/17421148448) metadata reports 20,127,079 bytes, SHA-256 `2e6b73850710cec122c367bf8b5583d437c2faf9df50fe873ca4bfcf3d72c198`. Compared release API digests with job output. No independent binary rehash.

- drmLLMstudio.exe — `2aa24d14f6e349be9c14fd9fb90ef584c0f1901a323ee7cf59adf7b7295b53a2`
- drm-stdio-local-worker.exe — `afb4bb64af2c1d48e7a3aef38a531b6360290485cb4f960974a43b177282edbb`, identical across 0.1.8, 531 and 534.
- README.md and SHA256SUMS.txt are separate assets. Only EXE and checksum file differ from 531.

Source confirms Tauri 0.1.9, initial 1265 × 760, exact release tag in EXE/cache key/header/footer, clipped footer, local HH:MM and manual tag selection. Browser fixture uses 531. [Owner observations](https://github.com/dreamkinRU/drmLLMstudio/issues/224#issuecomment-7908570925) support running 534. Physical Windows/WebView2 button → exit → relaunch → same history, measured window, 531 → 534 and RX 7800 XT Vulkan inference remain **NOT_RUN** in this review. Recheck changed candidate SHA and physical gates before release.
