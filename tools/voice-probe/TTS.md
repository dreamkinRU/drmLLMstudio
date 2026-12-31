# VOICE-08 — local TTS candidate (development only)

This is the next isolated voice-domain increment, not a Studio feature or final engine decision. No microphone, UI, production IPC, runtime building, installation, auto-download or cloud integration is included. Only Russian and English voices are surfaced. The existing ASR paths are unchanged.

## Candidate choice

**Windows System.Speech/SAPI** is the baseline: the Windows PowerShell 5.1 / .NET Framework adapter uses the OS-installed desktop voices. No new neural model or compiler is required to try it. This is a compatibility candidate, not an assertion of voice quality, offline availability, special voice rights, or inclusion on every Windows 10 installation. Windows can expose fewer SAPI voices than modern Settings; unavailable RU/EN voice is NOT_RUN, not silent English fallback. Only manually trusted local installed voices should be used and offline behavior must be physically verified. No system voice installation or registry changes.

Reviewed API: [GetInstalledVoices](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.getinstalledvoices), [SetOutputToWaveStream](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.setoutputtowavestream), [Speak](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.speak), [SetOutputToDefaultAudioDevice](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.setoutputtodefaultaudiodevice). Actual Windows PowerShell script execution remains NOT_RUN; only JS and fixture subprocesses were exercised here.

**Neural candidate for later measured comparison:** [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (repository metadata Apache-2.0) is a possible native offline runtime. Its published [TTS-model archives](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) include e.g. RU Irina and EN Amy int8 assets, seen 2026-12-31. These are sample comparison candidates, not approved voices or packages:

| Archive | Bytes | Published SHA-256 |
| --- | ---: | --- |
| vits-piper-ru_RU-irina-medium-int8.tar.bz2 | 21149417 | b0000a509f7551a80742eed5c43b8eb03f469cb9f0a42f6feee96ce0da0ebab8 |
| vits-piper-en_US-amy-low-int8.tar.bz2 | 21099246 | 93070ac9fadf512e56c46bdd0c5d2ce96b424fdc4e683d560167410bd2c4df7d |

[Piper upstream](https://github.com/OHF-Voice/piper1-gpl) repository metadata is GPL-3.0; neither repository license establishes the terms of an individual voice, model data or transitive dependency. Review distribution terms and voice permissions separately before choosing a product backend. No model downloaded, audited, synthesized or packaged in this step. No quality/speed claims from archive size alone. Evaluate pronunciation of RU/EN technical names, naturalness, synthesis/first-audible delay, RTF, CPU/RAM, contention with LLM and ASR, cancellation, and packaging/licensing before deciding.

## Windows argv encoding fix (2026-12-31)

Owner physical test on Windows 10 (console CP 65001, ANSI CP 1251) showed the sherpa-onnx CLI receiving mojibake: the child CRT re-encodes the wide command line with the system ANSI code page, so a Cyrillic UTF-8 phrase arrives as CP1251 bytes, sherpa-onnx logs `Non UTF8 encoded string is received`, and the synthesized Russian is unintelligible even though the WAV itself is healthy (PCM16 mono 22050 Hz, no clipping). ASCII English passes in any code page, which is why EN Amy was unaffected; `chcp 65001` does not change the child process ACP. Evidence: [issue #560 comment 8262017061](https://github.com/dreamkinRU/drmLLMstudio/issues/560#issuecomment-8262017061) (schema 4 compare of fixed phrase, `argv-default` vs `argv-doubleenc`).

`neural-smoke.mjs` now passes the phrase through `encodeArgvText`: on win32 with a detected system ANSI code page other than 65001 (registry `HKLM\SYSTEM\CurrentControlSet\Control\Nls\CodePage` value `ACP`, not the console code page reported by `chcp.com`) it decodes the UTF-8 bytes through that code page (`new TextDecoder('windows-1251').decode(Buffer.from(text,'utf8'))`), so the child CRT round-trips them back to the identical UTF-8 bytes (lossless on Windows; covered by unit test, and the owner confirmed intelligible playback of the fixed phrase with `utf8Warning=false`). ACP 65001 and non-Windows pass text through unchanged. For production integration prefer calling sherpa-onnx natively with a UTF-8 string instead of argv; this encoding is a CLI-harness workaround only.

## Neural audition CLI (neural-smoke.mjs)

`neural-smoke.mjs` synthesizes one fixed non-private phrase through a manually verified local sherpa-onnx binary and writes a new WAV. The output path must not exist; delete a stale file first. The CLI prints exactly one JSON result line (`schema`, `lang`, `engine`, `wallMs`, WAV metrics, `result: PASS`, `physicalAudibility: NOT_VERIFIED`) or, on failure, the real error message; it never prints engine stderr, chat or microphone content.

```powershell
$exe    = "$env:USERPROFILE\Downloads\drm-voice-ru-50353f7f\engine\sherpa-onnx-v1.13.8-win-x64-shared-MT-Release\bin\sherpa-onnx-offline-tts.exe"
$mdir   = "$env:USERPROFILE\Downloads\drm-voice-ru-50353f7f\model\vits-piper-ru_RU-irina-medium-int8"
$outDir = "$env:USERPROFILE\Downloads\drm-voice-neural-fix"
New-Item -ItemType Directory -Force $outDir | Out-Null
Remove-Item "$outDir\out-ru.wav" -ErrorAction SilentlyContinue
node tools/voice-probe/neural-smoke.mjs $exe "$mdir\ru_RU-irina-medium.onnx" "$mdir\tokens.txt" "$mdir\espeak-ng-data" "$outDir\out-ru.wav" ru
# Optional: pin the ANSI code page instead of chcp auto-detect
# $env:DRM_TTS_ANSI_CP = '1251'
(New-Object System.Media.SoundPlayer "$outDir\out-ru.wav").PlaySync()
```

The argv encoding fix above applies automatically (system ANSI code page auto-detected from the registry value `ACP`, `chcp.com` console page as fallback, explicit override with `DRM_TTS_ANSI_CP`). PASS means a healthy WAV was produced; the owner must still listen and confirm intelligibility.

## Prototype boundary

`tts.mjs` exposes list, synthesize and explicit playback with a local child process. Requests are typed and bounded: RU/EN, exact installed voice, plain text up to 600 UTF-16 code units, rate -5..5, volume 0..100. No text in arguments, SSML, command execution or automatic playback. Windows PowerShell receives UTF-8 JSON on stdin; synthesis returns voice-native PCM RIFF WAV via stdout, verified by Node (16 MiB output, max 120 seconds accepted); playback is synchronous via default audio device. The PowerShell memory stream is limited after synthesis, not a hard memory cap for the OS engine. Supervisor deadline default 60 seconds and cancellation kill the owned worker and await close; no audio/transcript files by design. Diagnostic stderr discarded. Trusted developer environment and installed voice provider required; protected binary identity, provider network isolation and output-device selection remain product requirements. Buffer clearing is best effort, not OS-level secure erasure.

`AudioTurnGate` is an isolated integration reference: stop active playback and wait for worker closure before granting capture lease; deny playback while capture leased. This has not been wired to the existing PTT lab or Studio; do not claim physical echo prevention. Wake word and barge-in remain disabled/unimplemented pending physical testing and design agreement.

## Run on Windows without rebuilding Studio

Use an existing checkout of this voice branch with Node 20+ and Windows PowerShell 5.1, from repository root. No execution-policy bypass: use the machine's approved local script policy.

```powershell
node tools/voice-probe/tts-smoke.mjs list
node tools/voice-probe/tts-smoke.mjs smoke
# Explicitly select a name returned by list; only this operation plays sound:
node tools/voice-probe/tts-smoke.mjs play ru "EXACT RUSSIAN VOICE"
node tools/voice-probe/tts-smoke.mjs play en "EXACT ENGLISH VOICE"
```

Smoke uses fixed non-private sentences, produces no audio file and reports per-language PCM format/duration/elapsed time only. Missing voice = NOT_RUN, worker or WAV validation error = FAIL. Synthesis PASS does not prove actual audible playback or quality. Playback completion reports physical audibility NOT_VERIFIED, owner must hear/confirm it. Verify with network disconnected; no private text/logs required. Never replay TTS while capture active.

`node --test tools/voice-probe/*.test.mjs` covers the candidate supervisor and independent audio-turn state machine with real fixture subprocesses, not SAPI or actual synthesized audio. No new dedicated CI or runtime build required for this JS/PowerShell increment.
