import React from "react";
import type { Level } from "../../../../packages/visual/runtime.mjs";
import type { StatusResult, HardwarePassport } from "../../../../packages/contracts/enums.generated";
import { Panel } from "../visual/metrics";
import { gib, usage } from "../visual/hardware";
import type { LocalModel } from "../models/plan";
import { useVoiceSettings, VOICE_STAGES, VOICE_ROOT, SCALE_DIR, LISTEN_DIR, SCALE_TEST_CMD, LISTEN_CMD, type VoiceSettings } from "../models/voiceSettings";

type Props = {
  status: StatusResult | null;
  hardware: HardwarePassport | null;
  localModel: LocalModel | null;
  notify: (level: Level, source: string, message: string) => void;
};

const VOICES: { id: VoiceSettings["voice"]; label: string }[] = [
  { id: "piper-irina-ru", label: "Piper Irina · RU · 22050 Гц (sherpa-onnx)" },
  { id: "sapi-ru", label: "SAPI · русский (Language=419)" },
  { id: "sapi-en", label: "SAPI · английский" },
];
const LANGS: { id: "ru" | "en" | "uk"; label: string }[] = [
  { id: "ru", label: "RU" },
  { id: "en", label: "EN" },
  { id: "uk", label: "UK (только tinyasr)" },
];

async function copyText(notify: Props["notify"], okLabel: string, text: string) {
  try {
    await navigator.clipboard.writeText(text);
    notify("info", "Голос", okLabel + " скопировано в буфер обмена. Выполните команду в PowerShell 5.1 из папки tools/voice-probe.");
  } catch (error) {
    notify("error", "Голос", "Не удалось скопировать: " + (error instanceof Error ? error.message : String(error)));
  }
}

// U07 «Голос»: one screen, 3x2 grid, no inner tabs (approved variant Е).
// Visual has no mic/STT/fs IPC, so nothing is faked: the panel stores settings
// and copies ready probe commands to the clipboard.
export function VoicePanel({ status, hardware, localModel, notify }: Props) {
  const { settings: s, update } = useVoiceSettings();
  const ram = usage(hardware);
  const sttModel = s.sttEngine === "tinyasr" ? "en-ru-uk.tzf + silero_vad.onnx" : "ggml-base.bin";
  const voiceLabel = VOICES.find(v => v.id === s.voice)?.label ?? s.voice;
  const scaleCommand = SCALE_TEST_CMD + " -Threads " + s.threads + " -TtsEngine " + s.ttsEngine;
  const verdict = "нет отчёта — запустите scale-тест";
  const diagnostic = [
    "drmLLMstudio · диагностика U07 Голос",
    "Core: " + (status?.state ?? "—"),
    "Модель: " + (localModel ? localModel.name + " · " + gib(localModel.sizeBytes) : "GGUF не выбрана"),
    "RAM: " + (ram === null ? "паспорт не запрошен" : ram.toFixed(1) + "% занято"),
    "STT: " + s.sttEngine + (s.vad ? " + VAD" : "") + " · язык " + s.lang + " · потоки " + s.threads,
    "TTS: " + s.ttsEngine + " · " + voiceLabel,
    "Языки: " + (s.langs.join(", ") || "нет") + " · фраз RU " + s.ruCount + " / EN " + s.enCount,
    "VoiceRoot: " + VOICE_ROOT,
    "Отчёты: " + SCALE_DIR + "\\scale-report.json · " + LISTEN_DIR + "\\listen-report.json",
    "VERDICT: " + verdict,
  ].join("\n");

  return <div className="voice-grid">
    <Panel id="voice-mic" title="Микрофон" action={<span className="chip">{s.source === "mic" ? "микрофон" : "WAV-файл"}</span>}>
      <div className="voice-controls">
        <label className="field"><span>Источник звука</span>
          <select value={s.source} onChange={e => update({ source: e.target.value as VoiceSettings["source"] })}>
            <option value="mic">Микрофон (запись через probe)</option>
            <option value="wav">WAV-файл</option>
          </select>
        </label>
        <p className="muted">Запись и распознавание выполняет внешний probe (PowerShell 5.1); встроенного микрофона в Visual нет, выполнение здесь не имитируется.</p>
        <div className="button-row">
          <button type="button" onClick={() => void copyText(notify, "Команда прослушки", LISTEN_CMD)}>Копировать команду прослушки</button>
          <span className="chip">drm-voice-listen.ps1</span>
        </div>
      </div>
    </Panel>
    <Panel id="voice-stt" title="Распознавание (STT)" action={<span className="chip">{sttModel}</span>}>
      <div className="voice-controls">
        <label className="field"><span>Движок STT</span>
          <select value={s.sttEngine} onChange={e => update({ sttEngine: e.target.value as VoiceSettings["sttEngine"] })}>
            <option value="tinyasr">tinyasr (en-ru-uk.tzf)</option>
            <option value="whisper">whisper.cpp (ggml-base.bin)</option>
          </select>
        </label>
        <label className="field"><span>Язык речи</span>
          <select value={s.lang} onChange={e => update({ lang: e.target.value as VoiceSettings["lang"] })}>
            <option value="auto">Авто</option>
            <option value="ru">Русский</option>
            <option value="en">Английский</option>
            <option value="uk">Украинский (tinyasr)</option>
          </select>
        </label>
        <label className="check"><input type="checkbox" checked={s.vad} onChange={e => update({ vad: e.target.checked })} />VAD (silero_vad.onnx)</label>
        <label className="field"><span>Потоки CPU: {s.threads}</span>
          <input type="range" min={1} max={8} value={s.threads} onChange={e => update({ threads: Number(e.target.value) })} />
        </label>
      </div>
    </Panel>
    <Panel id="voice-tts" title="Синтез речи (TTS)" action={<span className="chip">{s.ttsEngine}</span>}>
      <div className="voice-controls">
        <label className="field"><span>Движок TTS</span>
          <select value={s.ttsEngine} onChange={e => update({ ttsEngine: e.target.value as VoiceSettings["ttsEngine"] })}>
            <option value="auto">Авто (SAPI, иначе piper)</option>
            <option value="sapi">SAPI</option>
            <option value="piper">Piper / sherpa-onnx</option>
          </select>
        </label>
        <label className="field"><span>Голос</span>
          <select value={s.voice} onChange={e => update({ voice: e.target.value as VoiceSettings["voice"] })}>
            {VOICES.map(v => <option key={v.id} value={v.id}>{v.label}</option>)}
          </select>
        </label>
        <label className="field"><span>Текст для синтеза</span>
          <textarea rows={2} value={s.ttsText} onChange={e => update({ ttsText: e.target.value })} />
        </label>
        <p className="muted">Без русского SAPI-голоса probe сам переключается на piper/sherpa-onnx; RU-текст уходит через doubleenc (UTF-8 roundtrip).</p>
      </div>
    </Panel>
    <Panel id="voice-stages" title="Прослушка по этапам" action={<span className="chip">listen-report.json</span>}>
      <div className="voice-controls">
        <div className="stage-list">{VOICE_STAGES.map(st => <span key={st} className="chip">{st}</span>)}</div>
        <p className="muted">После запуска drm-voice-listen.ps1 в {LISTEN_DIR} появится listen-report.json: этапы orig → r16 → norm → r16norm → low8, recall по каждому движку и бейдж orig_raw_whisper (детектор 22050 vs 16000 Гц). Visual отчёт не читает, данные не подставляются.</p>
        <div className="button-row">
          <button type="button" onClick={() => void copyText(notify, "Команда прослушки", LISTEN_CMD)}>Копировать команду</button>
        </div>
      </div>
    </Panel>
    <Panel id="voice-langs" title="Языки и голоса" action={<span className="chip">{s.langs.join(" + ") || "—"}</span>}>
      <div className="voice-controls">
        {LANGS.map(l => <label key={l.id} className="check"><input type="checkbox" checked={s.langs.includes(l.id)} onChange={e => update({ langs: e.target.checked ? [...s.langs, l.id] : s.langs.filter(x => x !== l.id) })} />{l.label}</label>)}
        <div className="voice-row">
          <label className="field"><span>Фраз RU</span>
            <input type="number" min={1} max={200} value={s.ruCount} onChange={e => { const v = Number(e.target.value); if (Number.isInteger(v) && v >= 1 && v <= 200) update({ ruCount: v }); }} />
          </label>
          <label className="field"><span>Фраз EN</span>
            <input type="number" min={1} max={200} value={s.enCount} onChange={e => { const v = Number(e.target.value); if (Number.isInteger(v) && v >= 1 && v <= 200) update({ enCount: v }); }} />
          </label>
        </div>
        <p className="muted">Наборы scale-теста: 24 RU + 16 EN фраз по умолчанию; UK доступен только в tinyasr.</p>
      </div>
    </Panel>
    <Panel id="voice-diag" title="Диагностика и scale-тест" action={<span className="chip">{verdict}</span>}>
      <div className="voice-controls">
        <dl>
          <div><dt>Core</dt><dd>{status?.state ?? "—"}</dd></div>
          <div><dt>Модель</dt><dd>{localModel ? localModel.name + " · " + gib(localModel.sizeBytes) : "GGUF не выбрана"}</dd></div>
          <div><dt>RAM</dt><dd>{ram === null ? "паспорт не запрошен" : ram.toFixed(1) + "% занято"}</dd></div>
          <div><dt>VoiceRoot</dt><dd>{VOICE_ROOT}</dd></div>
        </dl>
        <p className="muted">Требуется PowerShell 5.1; зависимости probe лежат в VoiceRoot и сверяются по sha256 (tools/voice-probe, релиз u07-voice-probe).</p>
        <div className="button-row">
          <button type="button" onClick={() => void copyText(notify, "Команда scale-теста", scaleCommand)}>Запустить scale-тест</button>
          <button type="button" onClick={() => void copyText(notify, "Диагностика", diagnostic)}>Скопировать диагностику</button>
        </div>
      </div>
    </Panel>
  </div>;
}
