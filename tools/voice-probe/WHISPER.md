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

Use identical consented WAVs (16 kHz mono PCM16) with reviewed reference transcript, RU/EN/DE separately; include technical project names, quiet/noisy speech, silence and mixed-language speech as separately tagged cases. The tinyasr session is fixed-language, so mixed-language WER is a documented limitation, not automatic language routing. No private audio or transcripts in GitHub.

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
