import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "./style.css";

type Status = { state: string; modelRequired: boolean; inferenceAvailable: boolean };
type Gpu = { name: string; dedicatedBytes: string | null; software: boolean };
type Hardware = { cpu: string | null; logicalCpus: number | null; ramTotalBytes: string | null;
  ramAvailableBytes: string | null; gpus: Gpu[] | null; os: string | null; architecture: string };
function gib(value: string | null | undefined) {
  return value == null ? "Неизвестно" : (Number(value) / 1073741824).toFixed(2) + " GiB";
}
function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [hardware, setHardware] = useState<Hardware | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    invoke<Status>("read_status").then(value => { if (active) setStatus(value); },
      () => { if (active) setError("Не удалось получить состояние ядра."); });
    return () => { active = false; };
  }, []);
  async function refresh() {
    setBusy(true); setError(null);
    try { setHardware(await invoke<Hardware>("read_hardware")); }
    catch { setError("Аппаратный паспорт недоступен. Повтори запрос."); }
    finally { setBusy(false); }
  }
  return <div className="shell">
    <header><div className="brand"><span className="logo" aria-hidden="true">drm</span><div><h1>drmLLMstudio</h1><p>Первое рабочее окно · диагностика</p></div></div>
      <span className="state" role="status">{status?.state === "ready" ? "Ядро готово" : status?.state ?? "Подключение…"}</span></header>
    <div className="workspace">
      <aside aria-label="Состояние компонентов"><h2>Система</h2><dl><dt>Runtime</dt><dd>{status?.state ?? "Неизвестно"}</dd>
        <dt>LLM Engine</dt><dd>Не подключён</dd><dt>Изоляция</dt><dd>Не проверена</dd>
        <dt>Модель</dt><dd>Не загружена</dd></dl><p className="note">Локальная диагностика. Без сетевых запросов, фонового опроса или загрузки модели.</p></aside>
      <main><section className="panel console"><div className="section-title"><h2>Консоль</h2><span>Генерация недоступна</span></div>
        <div className="empty"><h3>Ядро подключено к интерфейсу</h3><p>Это диагностическая сборка, не чат. Подключение llama.cpp и проверка изоляции остаются открытыми.</p></div>
        <div className="composer"><textarea disabled placeholder="Ввод станет доступен после подключения движка" aria-label="Сообщение (недоступно)" /><button disabled>Отправить</button></div>
      </section>
      <section className="panel hardware"><div className="section-title"><h2>Аппаратный паспорт</h2><button onClick={refresh} disabled={busy || status?.state !== "ready"}>{busy ? "Чтение…" : hardware ? "Обновить" : "Получить данные"}</button></div>
        {error && <p className="error" role="alert">{error}</p>}
        {hardware ? <><div className="metrics"><article><h3>CPU</h3><strong>{hardware.cpu ?? "Неизвестно"}</strong><p>Логических ядер: {hardware.logicalCpus ?? "Неизвестно"}</p></article>
          <article><h3>RAM</h3><strong>{gib(hardware.ramTotalBytes)}</strong><p>Доступно: {gib(hardware.ramAvailableBytes)}</p></article>
          <article><h3>ОС</h3><strong>{hardware.os ?? "Неизвестно"}</strong><p>{hardware.architecture}</p></article></div>
          <h3>GPU</h3>{hardware.gpus === null ? <p>Данные недоступны</p> : hardware.gpus.length === 0 ? <p>Адаптеры не обнаружены</p> :
          <ul>{hardware.gpus.map((gpu, i) => <li key={i}>{gpu.name} · выделенная память {gib(gpu.dedicatedBytes)}{gpu.software ? " · программный адаптер" : ""}</li>)}</ul>}</> :
          <p>Данные будут получены по запросу из настоящего Rust Core.</p>}
      </section></main>
    </div><footer>Диагностический shell · не финальный Visual-дизайн · модель не запускается</footer>
  </div>;
}
const root = document.getElementById("root");
if (!root) throw new Error("Missing root");
createRoot(root).render(<App />);
