// Only stable, non-sensitive failure categories cross the UI/log boundary.
// Never expose browser-provided error.message, device labels or audio content.
const captureCodes = Object.freeze({
  NotAllowedError: ["MIC_PERMISSION_DENIED", "Доступ к микрофону запрещён или отклонён. Проверьте разрешение браузера и Windows."],
  PermissionDeniedError: ["MIC_PERMISSION_DENIED", "Доступ к микрофону запрещён или отклонён. Проверьте разрешение браузера и Windows."],
  NotFoundError: ["MIC_DEVICE_NOT_FOUND", "Микрофон не найден. Проверьте выбранное устройство ввода Windows."],
  DevicesNotFoundError: ["MIC_DEVICE_NOT_FOUND", "Микрофон не найден. Проверьте выбранное устройство ввода Windows."],
  NotReadableError: ["MIC_DEVICE_BUSY", "Не удалось открыть микрофон. Возможно, устройство занято другим приложением."],
  TrackStartError: ["MIC_DEVICE_BUSY", "Не удалось открыть микрофон. Возможно, устройство занято другим приложением."],
  SecurityError: ["MIC_CONTEXT_DENIED", "Доступ к аудио заблокирован контекстом или политикой браузера."],
  OverconstrainedError: ["MIC_CAPTURE_CONSTRAINT", "Устройство не поддерживает запрошенные параметры записи."],
  AbortError: ["MIC_CAPTURE_ABORTED", "Система прервала открытие микрофона."],
  TypeError: ["MIC_API_UNAVAILABLE", "API записи звука недоступен в этом браузере/контексте."],
});

export function classifyVoiceFailure(stage, error) {
  const name = error && typeof error.name === "string" ? error.name : "";
  let code, detail;
  if (stage === "capture") {
    [code, detail] = captureCodes[name] ?? ["MIC_CAPTURE_FAILED", "Не удалось открыть микрофон. Смотрите настройки браузера и Windows."];
  } else if (stage === "audio-context") {
    code = "MIC_AUDIO_CONTEXT";
    detail = "Не удалось инициализировать аудиоконтекст.";
  } else if (stage === "audio-rate") {
    code = "MIC_SAMPLE_RATE";
    detail = "Аудиоконтекст не поддерживает 16000 Гц.";
  } else if (stage === "worklet") {
    code = "MIC_WORKLET";
    detail = "Не загрузился локальный модуль обработки PCM.";
  } else if (stage === "engine") {
    code = "MIC_STT_ENGINE";
    detail = "Локальный движок распознавания отклонил запуск.";
  } else if (stage === "graph") {
    code = "MIC_AUDIO_GRAPH";
    detail = "Не удалось подключить граф захвата аудио.";
  } else if (stage === "resume") {
    code = "MIC_AUDIO_RESUME";
    detail = "Не удалось запустить поток аудиоконтекста.";
  } else {
    code = "MIC_UNKNOWN";
    detail = "Ошибка голосового ввода на неизвестном этапе.";
  }
  return { code, stage, message: `${detail} [${code}]` };
}
