# G2 — protected engine boundary, первый кандидат реализации

[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). Нет merge, нет G2 acceptance. Core baseline из коммита 4929698; Linux все CI checks PASS и Windows final job pending при первоначальном чтении. Native owner hardware не доказан.

| Задача | Реализовано | Ещё не продемонстрировано |
|---|---|---|
| TRUST-01 | SHA-256 + точная length content check на trusted opened file handle, bounded reading | Approved build manifest/provenance, dependency inventory, signed trust, фактическая launch identity и TOCTOU protection |
| SEC-01 | Проверенный pinned sandboxrs-windows API и integration constraints ниже | Native AppContainer launch, token/Job/ACL/handle/network/GPU proof |
| LLM-01 | Bounded v1 framed control/text codec, negotiation, malformed/truncated/oversize/UTF8 tests | Два реальных IPC transports, independent bounded queues и cancel priority, process lifecycle, fuzzing |
| LLM-03 | Только фиксированное 24-byte little-endian GGUF v2/v3 header recognition, synthetic fixtures | Изолированный фактический metadata/tensor inspection, registry integration, file identity, split checks |
| REF-BASE / LLM-02/04/05 | Не выполнено | Verified reference model/license/hash, llama-cpp-2 build, protected load/unload, фактическая fixed prompt generation/cancel/baseline |

## Wire candidate (внутренний worker protocol, не UI DTO)

28-byte little-endian header: magic DRMF (4), version (u16), kind (u8: 1 control/2 text), reserved zero (u8), connection-scoped generation (u64), sequence (u64), payload length (u32). Control header IDs zero; control payload — strict discriminated JSON, ≤1 MiB; text UTF-8 ≤64 KiB, nonzero generation и sequence. Invalid frames фатальны, не resynchronized. Zero-length payload invalid. Точный u64 не JS Number; внешний UI всё ещё использует string sequence. Explicit channel передан в codec; фактический transport должен изолировать control от data backpressure; codec alone не может доказать cancel priority. Hello/ack build ID check — это compatibility, не trust. Нет arbitrary exec command. Load artifact ID не является filesystem path или authorization. Все limits и internal wire layout предварительны.

## Isolation integration boundary

Проверенные исходники: [sandboxrs-windows 81e14e5](https://github.com/TarunKurella/sandboxrs-windows/tree/81e14e5567fab1b88236e0b89c6741e8aa5f8f58). Его SandboxChild владеет process tree/Job Object и не является std::process::Child. CORE-08 должен использовать narrow owned-child adapter без downgrading до plain processes. Force AppContainer вместо Auto если policy выбирает его; explicit narrow RW workspace, approved RO roots, env_clear, handle/stdio allowlist; проверять фактический token/job перед untrusted parsing. Upstream reported tests не являются нашим evidence. Нет sandbox execution implemented или claimed. MXC позже. Нет binary или real model запущено на этом шаге.

## Trust

sha2 0.10.9 direct pin — кандидат; фактический lock resolution в hosted CI и supply review требуются. Matching digest устанавливает только matching bytes read from a handle; не доказывает signed source, stable path, trust of DLLs или future bytes. Expected hash должен поступать из approved independent metadata. Нет launch permit produced. Code/data trust разделены.

## Evidence

19 новых тестов authored: 4 SHA-256, 12 protocol, 3 fixed header. Только synthetic data. Hosted CI должен валидировать build/test/Clippy/fmt и фактический lock; native model и isolation NOT RUN. Нет performance numbers asserted.

## Hosted evidence и toolchain constraint

[Ubuntu job 147974578562](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48207375053/job/147974578562), коммит `00e9a0f`: фактический workspace build и tests 77 passed / 0 failed / 1 ignored fixture. Применены все проверенные runner rustfmt hunks; точный resolved Cargo.lock захвачен из runner и восстановлен locked CI (без automatic workspace update). Финальная ревизия требует rerun. [Предыдущий CORE run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48206618821) завершён успешно на обеих OS. Sandboxrs 0.1.1 на pinned revision declares Rust 1.90 в Cargo.toml, в отличие от существующего Core verified 1.85.0. Предлагаемый следующий шаг: тестировать явно scoped sandbox build с 1.90+ перед решением о common toolchain upgrade или отдельно built isolation host; не снижать dependency MSRV или молчаливо ослаблять isolation. SEC-01 остаётся NOT RUN. Нет фактического model execution.

## SEC-01 source и compatibility follow-up

[SEC_01](SEC_01.md) записывает конкретные upstream ACL, termination, Job memory, probe и cleanup issues. Добавлен изолированный Rust 1.90 compile-only experiment с pinned source и четырьмя candidate corrections, не native isolation или production fork. Подготовлена CORE-08 generic owned process boundary; нет root-exit-as-tree-exit claim. Предыдущий G2 hosted CI для `f37a2ca` полностью green Linux/Windows ([run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48207580126)). Реальный model launch всё ещё blocked pending trust и SEC-01.

## Локальная верификация (2026-12-09, коммит 8e978ae)

`tools/llama-native` release build NOT RUN локально: bindgen требует libclang, отсутствующий в этом sandbox (UNAVAILABLE, ограничение окружения, не code failure). Hosted Windows CI (llama-native.yml) на main at 8e978ae зелёный, включая реальный CPU backend compile и tests без model. `tools/sandbox-compat` — `cfg(windows)`-gated compile-only и его pinned upstream отсутствует локально; hosted sandbox compatibility CI на main зелёный. Всё ещё NOT RUN и не claimed: verified/signed engine binary, real GGUF reference model native smoke (load/generate/cancel/unload), AppContainer token/Job native proof — это требует owner hardware и verified model artifact.

## G2 residual progress (2026-12-09, локально, Rust 1.100.0)

LLM-03 расширен: bounded GGUF v2/v3 metadata key/value inspection добавлен в `drm-llm::gguf::inspect_metadata` (все scalar types, flat arrays, limits на key/string/array sizes, nested arrays rejected); 6 synthetic-fixture tests, malformed inputs rejected. T-WIRE расширен: deterministic xorshift fuzz (fixed seed, 20k bit-flip mutations + exhaustive truncation) — нет panics, каждый accepted frame re-encodes/round-trips. TRUST-01 partial: `scripts/dependency_manifest.py` генерирует `docs/core/DEPENDENCY_MANIFEST.md` (78 locked packages с source+checksum) — только inventory, не signature/provenance approval. Workspace: 85 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. Всё ещё NOT RUN: real model smoke, signed binary, native AppContainer proof.
