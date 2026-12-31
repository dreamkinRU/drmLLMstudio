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

## VOICE-06 — manually imported profile and optional final precision pass

The existing unversioned three-file manifest still starts the same fast tinyasr lab (legacy development/physical-check compatibility). A new **schema 1** profile opts into stricter manual import and, optionally, a sequential Whisper CPU final pass. This does not change the browser assets, production Studio, or the default recognition engine. Example (replace every placeholder with the locally verified file and its actual metadata):

```json
{
  "schema": 1,
  "mode": "precision",
  "languages": ["ru", "en"],
  "threads": 2,
  "maxSeconds": 30,
  "modelBudgetMiB": 512,
  "tiny": {
    "exe": {"path":"tiny.exe","sha256":"<64 hex>","source":"<source>","revision":"<commit>","license":"<license>"},
    "model": {"path":"tiny.tzf","sha256":"<64 hex>","source":"<source>","revision":"<revision>","license":"<license>"},
    "vad": {"path":"vad.onnx","sha256":"<64 hex>","source":"<source>","revision":"<revision>","license":"<license>"}
  },
  "whisper": {
    "exe": {"path":"whisper-cli.exe","sha256":"<64 hex>","source":"<source>","revision":"<commit>","license":"<license>"},
    "model": {"path":"ggml-base.bin","sha256":"<64 hex>","source":"<source>","revision":"<revision>","license":"<license>"},
    "timeoutMs": 30000
  }
}
```

For fast mode set `mode` to `fast` and remove `whisper`. No auto-download, model conversion, cloud calls, arbitrary flags, language auto-detection or GPU activation. The schema requires explicit source/revision/license declarations and matching SHA-256, rejects non-RU/EN scopes, UNC paths and over-budget files. The model byte budget is **on-disk file size**, not a RAM ceiling; actual memory/CPU/LLM contention remains unmeasured. Use only a trusted local fixed drive and manually audited licenses/binaries/models: declarations are not legal validation, hash checks cannot guarantee model contents, prevent later mutation or sandbox the executable; mapped network drives are not detected. Product model importer and protected process ownership remain pending. Device selection remains the OS/browser default in this harness; explicit device selection belongs to the coordinated capture/Visual integration, not this profile.

When precision mode is explicitly selected, tinyasr emits all live partials, exits after EOF, and only then Whisper receives the bounded PCM as a WAV via stdin (`-f -`). Pinned whisper.cpp v1.9.6 supports `-otxt -of -` for stdout (no file creation). `-ng` forces CPU, language fixed to session RU or EN. No temporary audio/text files, no concurrent ASR processes by design; retained PCM is bounded to 60 seconds and cleared on completion/cancellation (best-effort buffer clearing, not secure OS memory erasure). If Whisper fails, times out or returns empty text, the original tinyasr draft is returned with `engine: tinyasr, precision: unavailable`; if tiny final is empty, the pass is skipped. The result is a draft only, never automatic chat send or command execution. A successful secondary result is not a measured accuracy improvement. HTTP terminal metadata is available to future integration; the existing lab UI still displays only draft text.

`node --test *.test.mjs` exercises verified import and profile policy, real **fixture** subprocess stdin/stdout, timeout, cancellation, fallback, resource bounds, and the original protocol tests. It does not execute Whisper or tinyasr binaries. Pinned upstream CLI support was inspected; actual Whisper stdin/stdout recognition and combined physical PTT remain NOT_RUN until tested with the previously built exact CPU artifact. No rebuild or dedicated CPU CI is required to exercise the JavaScript-only adapter manually with existing artifacts.

Headless recognition smoke (consented, non-silent PCM16 mono 16 kHz WAV, previously built binaries, no build):

```powershell
node tools/voice-probe/profile-smoke.mjs C:\asr\profile.json ru C:\asr\sample-ru.wav
node tools/voice-probe/profile-smoke.mjs C:\asr\profile.json en C:\asr\sample-en.wav
```

Reports mode, engine, fallback status, frames, nonempty final and offline wall/partial time only; no transcripts. A fallback is FAIL for the precision smoke, although the lab still preserves the tiny draft. This is a pipeline smoke, not WER or live latency.

## VOICE-08 — local speech output candidate

See [TTS.md](TTS.md) for the standalone Windows voice inventory, synthesis and explicit playback probe, and the unselected neural TTS comparison candidates. No UI, automatic playback or product engine selection.

See [INTEGRATION.md](INTEGRATION.md) for the Visual/Core handoff and bounded voice-command proposal adapter.

## VOICE-02/03 scale test — tinyasr vs whisper.cpp verdict harness (one-click)

`scale-test.ps1` + `scale-test.cmd` (Windows PowerShell 5.1, ps1 in UTF-8 BOM) run the comparative scale measurement for the U07 "keep one STT engine" decision on the owner's machine only, with zero manual steps: keep the `.cmd` next to the `.ps1` and double-click it. The script itself downloads and hash-verifies every dependency into `%USERPROFILE%\Downloads\drm-voice-ru-50353f7f` / `%USERPROFILE%\Downloads\drm-voice-scale\_tools` and writes nothing outside Downloads:

- `drm-voice-probe.exe` + `.sha256` from prerelease tag `u07-voice-probe` of this repo (built by `.github/workflows/voice-probe-release.yml` from the pinned upstream commit, rust 1.100.1, `cargo --release --locked --offline`);
- `en-ru-uk.tzf.gz` / `silero_vad.onnx.gz` from the pinned tinyasr commit c2e03f2 (verified by git blob SHA-1, gunzipped via .NET GZipStream);
- `whisper-bin-x64.zip` (whisper.cpp nightly b5907, the build linked from release v1.9.6; keep `Release\whisper-cli.exe` next to its DLLs) and `ggml-base.bin` from the pinned HF revision (SHA-256 `60ed5bc3…2efe`);
- `benchmark.mjs` from this repo at the pinned main SHA (SHA-256 verified);
- Node.js v22.24.0 win-x64 from nodejs.org only if `node` is not on PATH (verified against SHASUMS256.txt).

Samples are synthesized with the built-in Windows SAPI voices (ru-RU `Language=419`, en-US `Language=409`) via `SAPI.SpVoice` + `SpFileStream` (22 kHz 16-bit mono), resampled to 16 kHz mono PCM16 (required by `benchmark.mjs`), then both engines run through `node benchmark.mjs manifest.json` (tinyasr: `exe model vad lang wav threads`; whisper.cpp: `-m -f -l -t -otxt -of -nt -ng`). The script aggregates mean WER/RTF per language and overall, prints `VERDICT KEEP: <tinyasr|whisper.cpp>` and writes `scale-report.json`, `comparison.json`, `manifest.json`, `samples\*.wav` and `scale-test.log` under `%USERPROFILE%\Downloads\drm-voice-scale`. Caveat: inputs are TTS-synthesized with exact references and identical for both engines; real-mic input, streaming and VAD/LID are not covered. No models or binaries are bundled in git.
