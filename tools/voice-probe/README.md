# VOICE-01 — isolated tinyasr CPU probe (experimental)

Part of U07 / #560, not a Studio feature yet. This standalone Cargo workspace invokes the real upstream Rust streaming API: load an explicit model + VAD, push 20 ms frames, consume Partial/Commit/Replace, finish and print transcript. It never uses the microphone, GPU, a cloud service, Tauri IPC or system commands. Input file must be trusted, mono PCM16 16 kHz RIFF/WAVE (32 MiB cap); no resampler yet. Explicit language per session, no automatic language detection. Silero VAD and second pass are upstream implementation. No bundled models or automatic model downloads. Audio/transcript are not persisted by the probe (terminal output may be retained by the shell/host; use consented non-private test material).

## Upstream & preparation

- tinyasr pinned to [c2e03f26442ab2e4b9e14c3919a85eede2f86d84](https://github.com/dkaraush/tinyasr/commit/c2e03f26442ab2e4b9e14c3919a85eede2f86d84); API v10, Rust edition 2024, Apache-2.0 metadata. [License clarification #80](https://github.com/dkaraush/tinyasr/issues/80). Audit exact model/VAD provenance and redistribution terms before packaging; record SHA-256 locally.
- Obtain the selected uncompressed `.tzf` (decompress `.tzf.gz` outside the application) and compatible Silero VAD ONNX manually from the [upstream model source](https://huggingface.co/TelegramMessenger/TinyASR). Do not put model files/audio into this repository.
- Rust toolchain compatible with upstream edition and SIMD implementation required; MSVC x64 on Windows. The separate `prepare-upstream.ps1` uses partial/sparse checkout of the exact source SHA, skipping model blobs. The standalone Cargo dependency is a local path; the checked-in candidate lockfile records the two packages from upstream's empty dependency table and must be validated by actual `cargo --locked --offline`. Studio Cargo.lock is never touched.

## Windows PowerShell (from repository root)

```powershell
$env:CARGO_HOME = "$env:LOCALAPPDATA/drm-voice-probe/cargo"
$env:CARGO_TARGET_DIR = "$PWD/tools/voice-probe/target"
./tools/voice-probe/prepare-upstream.ps1
cargo test --locked --offline --manifest-path tools/voice-probe/Cargo.toml
cargo build --release --locked --offline --manifest-path tools/voice-probe/Cargo.toml
$exe = Join-Path $env:CARGO_TARGET_DIR "release/drm-voice-probe.exe"
Get-FileHash -Algorithm SHA256 C:\asr\model.tzf,C:\asr\silero_vad.onnx,C:\asr\sample.wav
& $exe C:\asr\model.tzf C:\asr\silero_vad.onnx ru C:\asr\sample.wav 2
```

Dependency fetch/build requires initial connectivity; inference must then work offline. Run the same command offline with the built executable; no manual native/shader build is needed for this standalone CPU experiment; existing PR CI remains governed by the repository classifier. Stdout is final text; stderr shows partial hypotheses and measured model loading, first partial compute, finish compute, total compute time (includes event reporting), RTF = compute time / audio duration. Offline compute time is not live microphone latency. Record exact commit, toolchain, hardware, language, file/model SHA-256, expected transcript and command exit code. Include silence, truncated WAV, mismatched model language and nonempty spoken file.

## Validation and next stages

The owner-authorized isolated Windows CPU workflow runs only on the dedicated branch when its workflow file is added/changed; it downloads public test fixtures by pinned blob identity in runner temp, never in the app. It tests English speech only. See [Whisper candidate and comparison protocol](WHISPER.md).

### Initial PR status

- Source/API inspection against pinned upstream: performed.
- Unit tests included for PCM decode, format/truncation/overflow, chunk padding, transcript append/replace/join.
- Rust toolchain and model execution: UNAVAILABLE in author environment; local Rust build/tests NOT RUN.
- Windows 10 microphone/file recognition, physical RX 7800 XT and comparative WER/latency: NOT RUN.
- Whisper adapter and production routing remain planned. No claim of functional Windows support or PASS until measured.

## VOICE-04/05 — development-only push-to-talk lab

RU/EN only. The new `--stream` mode accepts raw 16 kHz PCM16LE mono in 20 ms frames, up to 60 seconds. Stdout carries `ready`, ordered `ack`, full snapshot `partial` and terminal `final` with UTF-8 encoded as hex; EOF finalizes, process cancellation discards text. No raw audio stored. File-mode CLI remains available for benchmarks.

Build the **new** probe executable (the previous artifact does not support stream mode). A developer can run `node ptt.mjs local-config.json`, then open the exact localhost URL printed by the server. Node 20+ is a development tool, not a Studio runtime dependency. Create a local JSON manifest with `exe`, `model`, `vad` objects each containing `path` and `sha256`, plus `threads` (1–8). Use manually acquired trusted files; hash verification at startup is not protected launch provenance or mutation protection. Browser asks for microphone permission only after a click. Start / stop / cancel; the user can edit the final draft, never auto-send. Close the lab after testing. No network listener beyond 127.0.0.1, no private audio in CI or logs. Microphone and WebView2 physical tests still required. Whisper adapter and production Core/Policy/Visual integration remain pending; this is not an implemented Studio button.

Local tests: `node --test benchmark.test.mjs session.test.mjs ptt.test.mjs`. Real streaming smoke: public RU/EN WAVs only in dedicated isolated CPU CI; no claim of live microphone acceptance. Historical prior DE results unchanged, not future scope.
