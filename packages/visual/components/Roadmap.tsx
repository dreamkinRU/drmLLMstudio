import React, { useState } from "react";
import records from "./roadmap.json";
import "./roadmap.css";

const priorities = [
  ["01", "Skin Engine", "Смена темы за 100 мс без перезапуска модели. Проверить WebView2 под нагрузкой."],
  ["02", "Рабочие экраны", "Сверить центр управления и настройки с эталонами на одном масштабе."],
  ["03", "Границы ядра", "Перенести вызовы Tauri из React в типизированный адаптер. Начать с read_status."],
  ["04", "Сборка", "Разделить проверки Visual и нативного кода. Сохранить полную проверку релиза."]
];

export function Roadmap() {
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("");
  const [status, setStatus] = useState("");
  const term = query.trim().toLowerCase();
  const matches = records.filter(row =>
    row.stage.startsWith(group) && (!status || row.preview === status)
    && (!term || Object.values(row).some(value => value.toLowerCase().includes(term)))
  );
  return <section className="roadmap" aria-label="План разработки">
    <h2>Первые шаги</h2>
    <div className="roadmap-priorities">
      {priorities.map(([number, title, action]) => <article key={number} className="panel">
        <h3><span>{number}</span> {title}</h3><p>{action}</p>
      </article>)}
    </div>
    <h2>54 задачи и 109 решений</h2>
    <p>Снимок аудита двух ревизий. Слева main · 54a8246, справа Preview #193 · 4bdcf25.</p>
    <p className="muted">«Есть» означает найденный код или документ. «Граница» отмечает риск смешения ответственности. Приёмка проверяется отдельно.</p>
    <div className="roadmap-filters">
      <label>Поиск<input type="search" value={query} onChange={e => setQuery(e.target.value)}
        placeholder="ID, требование, файл или текст"/></label>
      <label>Раздел<select value={group} onChange={e => setGroup(e.target.value)}>
        <option value="">Все пункты</option><option value="G">Задачи</option><option value="S">Решения</option>
      </select></label>
      <label>Статус Preview<select value={status} onChange={e => setStatus(e.target.value)}>
        <option value="">Все статусы</option>
        {["Граница","Частично","Есть","Не найдено","Не проверено"].map(s => <option key={s}>{s}</option>)}
      </select></label>
    </div>
    <p aria-live="polite">Найдено {matches.length} из {records.length}</p>
    {matches.length === 0 && <button onClick={() => {setGroup(""); setStatus(""); setQuery("");}}>Сбросить фильтры</button>}
    {matches.map(row => <details className="panel" key={row.id}>
      <summary><b>{row.id}</b> {row.title} <small>{row.main} → {row.preview}</small></summary>
      <p>{row.note}</p>
      {row.criterion && <p><b>Критерий</b> {row.criterion}</p>}
      {row.dependencies && <p><b>Зависимости</b> {row.dependencies}</p>}
      {row.requirements && <p><b>Требования</b> {row.requirements}</p>}
      <p className="muted">{row.stage} · {row.source} · {row.change}</p>
    </details>)}
  </section>;
}
