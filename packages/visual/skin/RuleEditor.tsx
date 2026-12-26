import React, { useMemo, useState } from "react";
import { filterBySeverity, registry, runRules, severities } from "../rules.mjs";
import type { Config, Finding } from "../runtime.mjs";
import "./RuleEditor.css";

type SeverityFilter = "ALL" | Finding["severity"];
const tierNames: Record<string, string> = { core: "системные", default: "базовые", custom: "пользовательские" };

export function RuleEditor({ config, findings }: {
  config: Config;
  findings?: Finding[];
}) {
  const [severity, setSeverity] = useState<SeverityFilter>("ALL");
  const audited = useMemo(() => findings ?? runRules(config), [config, findings]);
  const visibleRules = filterBySeverity(registry, severity);
  const visibleFindings = filterBySeverity(audited, severity);
  return <fieldset className="rule-editor">
    <legend>Редактор правил · визуальный аудитор</legend>
    <label className="rule-editor-control">Критичность
      <select aria-label="Фильтр критичности" value={severity}
        onChange={event => setSeverity(event.target.value as SeverityFilter)}>
        <option value="ALL">Все критичности</option>
        {severities.map(level => <option key={level} value={level}>{level}</option>)}
      </select>
    </label>
    <div className="rule-editor-summary" aria-live="polite">
      Правил: {visibleRules.length} · Нарушений: {visibleFindings.length}
    </div>
    {visibleRules.length === 0
      ? <p className="rule-editor-empty">Нет правил с выбранной критичностью.</p>
      : <ul className="rule-editor-list">{visibleRules.map(rule =>
          <li key={rule.id} data-rule-id={rule.id} data-severity={rule.severity}>
            <div><b>{rule.id}</b><span className={"rule-severity " + rule.severity.toLowerCase()}>{rule.severity}</span></div>
            <small>{tierNames[rule.tier] ?? rule.tier}{rule.tier === "core" ? " · защищено" : ""}</small>
            <p>{rule.fix}</p>
          </li>)}</ul>}
    <h4>Результаты аудита</h4>
    {visibleFindings.length === 0
      ? <p className="rule-editor-empty">Нет нарушений с выбранной критичностью.</p>
      : <ul className="rule-editor-list rule-editor-findings">{visibleFindings.map((finding, index) =>
          <li key={finding.id + ":" + index} data-severity={finding.severity}>
            <div><b>{finding.id}</b><span className={"rule-severity " + finding.severity.toLowerCase()}>{finding.severity}</span></div>
            <p>{finding.message}</p>
          </li>)}</ul>}
    <p className="rule-editor-note">Базовый режим: просмотр реестра и результатов аудита. Системные правила защищены; редактирование пользовательских правил не включено.</p>
  </fieldset>;
}
