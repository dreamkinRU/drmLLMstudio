# Native Runtime/Shader candidate contract — drmLLMstudio

**Status: integrity-only and static-inspection-only / opt-in / NOT a supported source-built release contract.**

The drmLLMstudio experimental recipe from Preview 745 is captured as a read-only plan. Its patched Vulkan loader and `drm-shaders.pack` must be built and validated as one compatible unit, not independently switched. This contract is internal to drmLLMstudio and does not depend on external build managers.

Run from a **clean** Studio checkout:

```powershell
python tools/engineering/runtime_shader_contract.py plan --source .
python tools/engineering/runtime_shader_contract.py inspect-candidate --source . --assets C:\isolated\runtime --raw-spv C:\isolated\raw-spv
python tools/engineering/runtime_shader_contract.py seal-candidate --source . --assets C:\isolated\runtime --output C:\isolated\evidence\candidate.json
python tools/engineering/runtime_shader_contract.py verify-candidate --assets C:\isolated\runtime --receipt C:\isolated\evidence\candidate.json --source .
python tools/engineering/runtime_shader_contract.py verify-release --assets C:\portable --sums C:\release\SHA256SUMS.txt
python -m unittest discover -s tools/engineering -p test_runtime_shader_contract.py -v
```

## Hermetic Windows compile dry-run

`plan` emits `drm.runtime-shader-hermetic-plan.v1` with `status=PLAN_ONLY_NOT_RUN` and `executionAllowed=false`. It records the clean source SHA, nine compile-input SHA-256 fingerprints, exact `llama-cpp-2` / `llama-cpp-sys-2` `0.1.161` lock entries and checksums, the historical Preview 745 recipe SHA, isolated paths, offline registry requirements and the dependency DAG. Runtime and Shader Pack form one coupled build group; Desktop depends on both, while Frontend remains independent. A shader-only rebuild is not declared independent of the linked Vulkan runtime.

The plan requires exactly one isolated `llama-cpp-sys-2-0.1.161` source directory, rejects symlinks and ambiguous lock packages, and limits writes to isolated directories. It does not execute a compiler, packager, candidate binary, download or GPU command. The isolated upstream source fingerprint is **NOT RUN** until that registry copy exists.

The historical recipe pins Rust `1.100.1`, Ninja and the crate versions, but does not establish exact CMake, Ninja, Python, MSVC, Windows SDK or Vulkan SDK versions. `toolPins.status` therefore remains `INCOMPLETE_OWNER_PIN_REQUIRED`; these pins and a real Windows compile require a separate owner-approved gate. Accepted Preview 745 reused an existing Runtime, so that historical result is not evidence of a new source build.

## Static PE and loader/pack inspection

`inspect-candidate` reads the exact eight-asset inventory and emits `drm.runtime-shader-inspection.v1` with `status=INSPECTION_ONLY_NOT_EXECUTED`. It never loads or executes a candidate binary.

- PE inspection parses static import descriptors in Python, requires x86-64 images, resolves local DLL edges case-insensitively and computes closure from the explicit worker, Vulkan and common-library roots. Unknown non-allowlisted dependencies fail closed. The exact system-DLL allowlist is in `runtime_shader_contract.py`; allowlisting does not prove system versions. Delay imports, dynamic loads and system compatibility remain **NOT VERIFIED**.
- Loader/pack inspection requires the raw `.spv` directory from the same isolated build. It validates SPIR-V headers, exact name inventory, raw sizes, CRC32, pack bounds, duplicate names and absence of trailing data. It records the `ggml-vulkan.dll` and loader-source SHA-256 values.
- A metadata match is reported as `STATIC_METADATA_MATCH_DECODE_AND_LOADER_EXECUTION_NOT_RUN`, not as compatibility PASS. XPRESS-Huffman decoding, registered slot identity in the built DLL, loader execution and Vulkan behavior still require independent Windows evidence.

## Integrity and release receipts

`seal-candidate` and `verify-candidate` only check exact eight filenames, non-symlink files, SHA-256, source fingerprints, stable toolchain declaration, size budget (49,901,568 bytes) and minimal shader pack header. They do not implicitly run the static inspector. The receipt is explicitly `CANDIDATE_UNVERIFIED`; a hash is not an authenticity certificate, trusted build status or launch permit.

`verify-release` cross-checks a local Portable folder against the one-click updater `SHA256SUMS.txt` manifest — the same file the in-app updater downloads and compares before replacing changed files. Its CLI dispatch has a dedicated regression test.

The synthetic suite covers positive and negative contract, dry-run, PE-import and raw-SPIR-V/pack cases without Rust, Vulkan SDK, GPU or candidate execution. Real Windows native compilation, independent shader decoding, loader execution, PE system-version closure, Vulkan proof and owner acceptance remain **NOT RUN**.

No changes to Shader Freeze, Preview 745, default profiles, releases or the one-click differential updater.

## Offline CPU worker compile evidence (#475)

`.github/workflows/hermetic-worker.yml` is a separate **path-filtered pull_request/manual** GitHub-hosted Windows workflow. The PR trigger is limited to the workflow, evidence helpers, lock/manifests and worker inputs; no `pull_request_target` or push trigger is used. It uses an ephemeral isolated `CARGO_HOME`, vendor and target directory; runs locked `cargo fetch` and `cargo vendor --versioned-dirs`; stages flat `.crate` archives; verifies every lock checksum, vendor file and archive with `verify_locks.py`; then compiles only `drm-stdio-local-worker` with `local-worker`, Rust `1.100.1`, `--release --locked --offline` and no Vulkan feature. During the compile it records an outbound Windows firewall block and loopback discard proxies, and removes the firewall rule in `finally`.

The artifact schema `drm.hermetic-worker-build.v1` records source/lock/manifest/worker-source hashes, deterministic vendor-tree SHA-256, Cargo vendor output/config/build-script hashes, tool observations, network before/during/after state and worker PE SHA-256. `PASS_OFFLINE_CPU_WORKER_COMPILE_ONLY` means only that this CPU compile completed with Cargo offline and the recorded network controls. It is **not** Runtime/Shader coupling proof, Vulkan linkage, loader execution, physical Windows 10/RX 7800 XT acceptance, a trusted release or permission to close #354. The incomplete Runtime/Shader tool-pin gate above remains unchanged.

## Relation to drmLLMstudio gates

- **R1 protected inference** ([#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159)): this contract does not unfreeze R1. `CANDIDATE_UNVERIFIED` and static inspection are not trust markers for AppContainer/DACL paths; SEC-01/TRUST-01 and release gates remain unchanged.
- **One-click update**: the updater compares local SHA-256 against the stable Release manifest and never promotes an unverified candidate. A sealed receipt or inspection report is input to a future owner decision, not an update trigger.
- **Portable scope**: the eight-asset budget (49,901,568 bytes) matches the current Portable worker inventory; any change requires a new Release Scope Manifest.
- **CI**: synthetic tests only. Real Windows native compile requires exact tool pins, a separate branch and an owner-approved gate, per [DEVELOPMENT_REGULATION](DEVELOPMENT_REGULATION.md).


## Изолированный эксперимент компиляции (#354, Builder #45)

По отдельному разрешению владельца подготовлен один Windows CI-проход на ветке `engineering/runtime-shader-candidate-354`. Он запускается только при открытии Draft PR и только на первой попытке. Это доказательство сборки связки Runtime + Shader Pack из исходников, **не** выпуск, не Shader Freeze, не разрешение на запуск, не приёмка R1. Способность повторно собирать Shader Pack отдельно от совместимого native loader не доказана и не разрешена.

- `build_runtime_shader_candidate.py prepare`: точный SHA чистого checkout, отдельная копия исходников из git archive, собственные Cargo home/vendor/target, проверка всех архивов и файлов vendor по Cargo.lock, затем ровно три локально изменённых файла upstream и явное обновление их файловых checksum. Исходный lock и package checksum остаются неизменными. Существующий кэш загруженных архивов только читается; готовые Runtime/Shader не используются.
- Rust 1.100.1, x64, SDK 1.4.363.1 с зафиксированным SHA-256; версии и SHA-256 реально разрешённых инструментов Windows записываются до сборки и проверяются после неё. Это привязка к одному фактическому окружению, не доказательство побитовой воспроизводимости между разными runner.
- `compile`: ровно один cargo build --release --locked --offline; сеть допускается только при предварительной загрузке зависимостей, затем ограничена Cargo offline, локальными discard-proxy и правилами Windows Firewall для конкретных исполняемых файлов инструментария (не полная изоляция хоста). Владельческий read-only план по-прежнему не даёт разрешения на произвольное исполнение.
- Комплект содержит ровно 8 файлов: worker, 6 DLL, Shader Pack. Проверяются SHA-256, предельный размер, PE зависимости, записи SPIR-V, независимое декодирование Windows Cabinet с соответствием SHA-256 сырых SPIR-V и четыре повреждённых варианта. `source-build.json` появляется только после всех этих проверок.
- Результат `PASS_COMPILE_PACK_DECODER_ONLY` означает только compile/pack/decode; `CANDIDATE_UNVERIFIED`, `launchAuthorized=false`, loader DLL execution и физический Vulkan GPU — NOT RUN. До дальнейшего выделенного доказательства совместимости нельзя использовать этот кандидат в Builder как доверенный профиль. Frontend и Desktop в этом job не компилируются.
- Артефакты только Actions, не Preview/Stable; без изменения accepted Shader Freeze, без записи в shared cache, без запуска Studio. Никаких автоматических повторных попыток или публикации при ошибке. Фактический CI и его результат фиксируются в #354 и Builder #45.

