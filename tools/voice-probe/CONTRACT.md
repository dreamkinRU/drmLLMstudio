# VOICE-04 — предлагаемый контракт SpeechRecognizer / session lifecycle (v0.3, proposal to Lead)

`contractVersion: "0.3"` — каждый артефакт контракта (session lifecycle, SpeechRecognizer, capabilities) обязан нести это поле; потребитель обязан отклонять несовпадающую версию (по аналогии с `contractVersion:'0.2'` в voice-command.mjs).

Статус: **proposal**, не принято. Относится к #560 (U07). Ничего из этого не входит в production: контракты должны быть приняты владельцами Core/Policy/Visual до любых shared-изменений. Dev-харнесс в `tools/voice-probe` (session.mjs, ptt.mjs, voice-command.mjs) — только reference implementation.

## 1. Session lifecycle (state machine)

Состояния: `idle → acquiring → listening → finalizing → completed | failed | cancelled`.

| Переход | Триггер | Гарантия |
|---|---|---|
| idle → acquiring | явный user gesture (PTT start) | захват микрофона только после клика; никогда auto |
| acquiring → listening | worker выдал `ready` | модель+VAD загружены, язык зафиксирован на сессию |
| listening → listening | каждый фрейм 20 мс PCM16LE mono 16 кHz (640 байт) | ordered `ack` с seq = frames; partial — полный snapshot текста |
| listening → finalizing | stop (PTT release / timeout 60 с) | движок завершает, ожидается `final` |
| finalizing → completed | `final` + чистый close(0) | текст в draft, никогда auto-send |
| любой → cancelled | cancel / microphone disconnect | discard текста, движок убивается, ресурсы освобождены |
| любой → failed | protocol error / unexpected close | fail-closed, сессия не переиспользуется |

Инварианты (проверены в session.test.mjs): не более одной активной сессии; `MAX_FRAMES = 3000` (60 с); partial/final — hex UTF-8, валидируется fatal-decoder; событие после terminal — ошибка; буфер протокола ≤ 256 KiB; stderr движка не сохраняется.

## 2. SpeechRecognizer contract (кандидат для Core)

```ts
interface SpeechRecognizer {
  // ru | en only; фиксируется на создание сессии, без auto-detect
  createSession(lang: 'ru' | 'en', profile: ModelProfile): Promise<VoiceSession>;
  // PTT: start/stop/cancel; финал попадает в chat draft, не отправляет
}
```

- Profile = ручной импорт с provenance: path + SHA-256 + source + revision + license (schema 1, см. README VOICE-06). Бюджеты: threads 1–8, maxSeconds ≤ 60, modelBudgetMiB.
- Движки: tinyasr (fast, default) → опциональный whisper.cpp CPU precision pass после закрытия tiny. Fallback метаданные explicit. Никаких cloud вызовов.
- Lifetime: сессия привязана к окну/диалогу; reconnect после потери сервера — по сохранённому endpoint, как в DEV Live (см. docs/DEV_LIVE.md), но для voice — пересоздание сессии, текст не восстанавливается из partial.

## 3. Capability / permission contract (кандидат для Policy)

- Новая scoped capability `voice-capture`: только `main` window, только после явного user gesture; wake word / barge-in **выключены по умолчанию** (VOICE-08 — отдельное решение движка).
- `voice.tts` — отдельная capability: list/synthesize/play/cancel, без автоматического воспроизведения.
- до захвата audio lease: cancel playback и await worker close (см. INTEGRATION.md); voice не является авторизацией (VOICE-07): command routing только через существующий PolicyEngine с trusted confirmation UI; speech = proposal в draft. Voice-события (partial/final/submit) — это assertions адаптера, **не trusted input** для Policy: никакой user-provided transcript/JSON не передаётся как доверенный контекст.
- Микрофонное отключение mid-session → cancelled, черновик очищается, UI честно сообщает.
- Reconnect после потери сервера пересоздаёт сессию: partial-текст **не** переживает reconnect, восстанавливается только final из изолированного хранилища.

## 4. Открытые вопросы к Lead

1. Где жить типам: contracts crate vs platform adapter (сейчас dev-харнесс в tools/voice-probe).
2. Resource reservation: интеграция с существующим Resource Simulator/budget (CORE-07), а не отдельный бюджет.
3. Аудио turn coordination с TTS: единый audio lease owner.
4. Reconnect: решено — сессия пересоздаётся, partial не переживает (см. §3 capabilities).
5. Физическая приёмка: Win10 микрофон, disconnect, PTT latency — NOT_RUN до замера на оборудовании владельца.
