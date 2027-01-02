# VOICE-02 / VOICE-03 — candidate and comparison

Whisper.cpp candidate: stable [v1.9.6](https://github.com/ggml-org/whisper.cpp/releases/tag/v1.9.6), commit [96ec4d9823e9d0211944172da35f9f29134af990](https://github.com/ggml-org/whisper.cpp/commit/96ec4d9823e9d0211944172da35f9f29134af990). Reviewed actual CLI switches and GGML_VULKAN option. Build/run **NOT RUN**; no existing Studio shader/runtime artifacts or cache identities should be reused or modified. Vulkan compilation is a later separately authorized step.

## Isolated Windows development build (when authorized)

In a separate directory outside the Studio checkout:

```powershell
git init whisper-voice-candidate
git -C whisper-voice-candidate remote add origin https://github.com/ggml-org/whisper.cpp.git
git -C whisper-voice-candidate fetch --depth 1 origin 96ec4d9823e9d0211944172da35f9f29134af990
git -C whisper-voice-candidate checkout --detach FETCH_HEAD
git -C whisper-voice-candidate rev-parse HEAD
cmake -S whisper-voice-candidate -B whisper-voice-candidate/build-cpu -DGGML_VULKAN=OFF -DWHISPER_BUILD_EXAMPLES=ON -DWHISPER_BUILD_TESTS=OFF
cmake --build whisper-voice-candidate/build-cpu --config Release --target whisper-cli
# Only with separate permission for Vulkan compilation:
cmake -S whisper-voice-candidate -B whisper-voice-candidate/build-vulkan -DGGML_VULKAN=ON -DWHISPER_BUILD_EXAMPLES=ON -DWHISPER_BUILD_TESTS=OFF
cmake --build whisper-voice-candidate/build-vulkan --config Release --target whisper-cli
```

Check the exact source SHA and SDK identity; manually import a multilingual Whisper model (e.g. small quantized for trial), record the exact model and executable SHA-256. Do not copy a new shader pack into Studio. CPU run uses `--no-gpu`; Vulkan run requires logs demonstrating actual GPU selection, not just a successful build or an enabled flag.

## Comparable input and measurement

Use identical consented WAVs (16 kHz mono PCM16) with reviewed reference transcript, RU/EN separately; include technical project names, quiet/noisy speech, silence and mixed-language speech as separately tagged cases. The tinyasr session is fixed-language, so mixed-language WER is a documented limitation, not automatic language routing. No private audio or transcripts in GitHub.

Use `benchmark.mjs` as a development-only Node 20+ harness (not a Studio runtime dependency). It scores Unicode normalized word edit distance, runs the two CLIs sequentially, captures wall time and RTF including load/process overhead, hashes executable/model/audio inputs and returns JSON without transcript content. No cloud requests. This does not measure live microphone latency, RAM/VRAM, CPU utilization or GPU backend; those require physical evidence.

Create a local JSON manifest, not committed:

```json
{
  "tinyExe": "C:/asr/drm-voice-probe.exe",
  "vad": "C:/asr/silero_vad.onnx",
  "whisperExe": "C:/asr/whisper-cli.exe",
  "whisperModel": "C:/asr/ggml-small.bin",
  "whisperMode": "cpu",
  "threads": 2,
  "samples": [
    {"id":"ru-01","lang":"ru","wav":"C:/asr/ru-01.wav","tinyModel":"C:/asr/en-ru-uk.tzf","reference":"Проверка голосового ввода"}
  ]
}
```

```powershell
node --test tools/voice-probe/benchmark.test.mjs
node tools/voice-probe/benchmark.mjs C:\asr\manifest.json
```

Record Windows version, CPU/GPU model and driver, power profile, concurrent LLM state, model sizes, repeated-run distributions and actual Vulkan backend log/telemetry separately. A failed process is FAIL, no score substituted; silence uses insertion count with WER null. Keep both engine candidates open until same-corpus comparison and owner acceptance.

## Owner-authorized isolated CPU comparison

One push-triggered workflow on the candidate branch, independent of Studio build caches. Reuses the exact previous tinyasr EXE by artifact ID and SHA-256, builds pinned whisper.cpp statically with Vulkan/CUDA off, downloads the pinned multilingual base model (not a product dependency), then processes the same two public WAVs with two threads per engine. No model or audio is uploaded as a workflow artifact.

- EN: public JFK fixture, full reference WER.
- RU: [upstream MIT repository examples](https://github.com/wudale/whisper-asr-server/tree/f86a51a04e5c9e6b82dc9f22c01ada4cb8c40c5f/samples), pinned Git blobs; upstream provides only the opening phrase, so schema 2 reports prefix edits/exact and **null WER**. Their recording method is not independently verified. These samples are smoke evidence only, not a representative benchmark.
- Whisper model: [multilingual base pinned revision](https://huggingface.co/ggerganov/whisper.cpp/blob/0b364b566045a405be7225ee1e415a073e04da77/ggml-base.bin), SHA-256 verified. CPU only; no claim of high accuracy until a full corpus is scored.

The report has no raw transcripts, separates cold process RTF from tinyasr internal compute RTF, and records input hashes. No quantitative quality acceptance threshold is implied by successful process execution. The physical corpus (speech from multiple speakers, full transcriptions, commands, noise/silence/mixed language, LLM contention) remains required.

Owner clarification: product RU/EN only. Historical DE observations remain evidence, never a current fixture or extra model requirement. Automatic language detection and RU/EN code-switching remain unverified.

## Stream latency probe (VOICE-03, dev harness)

`latency-probe.mjs` измеряет first nonempty partial и final latency поверх stream-протокола (`session.mjs`) без реальной модели: mock worker эмитит ready/ack/partial/final с настраиваемыми задержками, метрики считаются по таймстампам событий. Запуск: `node latency-probe.mjs <frames>` → JSON; тесты: `node --test latency-probe.test.mjs`. Это синтетический замер — не доказательство live microphone latency; физический замер на Win10 остаётся NOT_RUN.
