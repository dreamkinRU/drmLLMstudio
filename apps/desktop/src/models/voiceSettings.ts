import { useState } from "react";
import { readLocalPreference, saveLocalPreference } from "../platform/preferences";

export type SttEngine = "tinyasr" | "whisper";
export type TtsEngine = "auto" | "sapi" | "piper";
export type VoiceLang = "auto" | "ru" | "en" | "uk";
export type VoiceSource = "mic" | "wav";
export type VoiceId = "piper-irina-ru" | "sapi-ru" | "sapi-en";

export type VoiceSettings = {
  sttEngine: SttEngine;
  ttsEngine: TtsEngine;
  vad: boolean;
  lang: VoiceLang;
  threads: number;
  source: VoiceSource;
  voice: VoiceId;
  ttsText: string;
  langs: string[];
  ruCount: number;
  enCount: number;
};

export const DEFAULT_VOICE_SETTINGS: VoiceSettings = {
  sttEngine: "tinyasr",
  ttsEngine: "auto",
  vad: true,
  lang: "auto",
  threads: 4,
  source: "mic",
  voice: "piper-irina-ru",
  ttsText: "Привет! Это проверка синтеза речи в drmLLMstudio.",
  langs: ["ru", "en"],
  ruCount: 24,
  enCount: 16,
};

// U07 voice probe layout on the Windows host (see tools/voice-probe and the
// u07-voice-probe release). Paths are shown as-is; Visual reads no files.
export const VOICE_ROOT = "%USERPROFILE%\\Downloads\\drm-voice-ru-50353f7f";
export const SCALE_DIR = "%USERPROFILE%\\Downloads\\drm-voice-scale";
export const LISTEN_DIR = "%USERPROFILE%\\Downloads\\drm-voice-listen";
export const SCALE_TEST_CMD = 'powershell -NoProfile -ExecutionPolicy Bypass -File ".\\drm-voice-scale-test.ps1"';
export const LISTEN_CMD = 'powershell -NoProfile -ExecutionPolicy Bypass -File ".\\drm-voice-listen.ps1"';
export const VOICE_STAGES = ["orig", "norm", "r16", "r16norm", "low8", "orig_raw_whisper"];

function loadVoiceSettings(): VoiceSettings {
  try {
    const raw = readLocalPreference("voiceSettings", "");
    if (!raw) return { ...DEFAULT_VOICE_SETTINGS };
    const parsed = JSON.parse(raw) as Partial<VoiceSettings>;
    return { ...DEFAULT_VOICE_SETTINGS, ...parsed };
  } catch {
    return { ...DEFAULT_VOICE_SETTINGS };
  }
}

export function useVoiceSettings() {
  const [settings, setSettings] = useState<VoiceSettings>(loadVoiceSettings);
  const update = (patch: Partial<VoiceSettings>) =>
    setSettings(prev => {
      const next = { ...prev, ...patch };
      saveLocalPreference("voiceSettings", JSON.stringify(next));
      return next;
    });
  return { settings, update };
}
