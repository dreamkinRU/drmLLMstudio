import React, { useEffect, useMemo, useState } from "react";
import { filterBySeverity, registry, runRules, severities } from "../rules.mjs";
import { validateCustomRules } from "../runtime.mjs";
import type { Config, CustomRule, Finding } from "../runtime.mjs";
import "./RuleEditor.css";

type SeverityFilter = "ALL" | Finding["severity"];
const tierNames: Record<string, string> = { core: "системные", default: "базовые", custom: "пользовательские" };
const foregroundNames: Record<string, string> = { text: "Текст", muted: "Вторичный текст", accent: "Акцент", ok: "Успех", warn: "Предупреждение", error: "Ошибка" };
const cloneRules = (rules: CustomRule[]): CustomRule[] => JSON.parse(JSON.stringify(rules)) as CustomRule[];
const nextRuleId = (rules: CustomRule[]) => {
  let index = 1;
  while (rules.some(rule => rule.id === `CUSTOM-RULE-${index}`)) index += 1;
  return `CUSTOM-RULE-${index}`;
};
const newRule = (id: string): CustomRule => ({
  version: 1,
  id,
  enabled: true,
  severity: "WARNING",
  condition: { type: "contrast", foreground: "text", background: "bg", minContrast: 4.5 },
  message: "Пользовательская проверка контраста",
  fix: "Настроить семантические цвета или порог",
});

export function RuleEditor({ config, findings, onChange }: {
  config: Config;
  findings?: Finding[];
  onChange?: (config: Config) => void;
}) {
  const appliedCustom = config.rules.custom ?? [];
  const serialized = JSON.stringify(appliedCustom);
  const [severity, setSeverity] = useState<SeverityFilter>("ALL");
  const [draft, setDraft] = useState<CustomRule[]>(() => cloneRules(appliedCustom));
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const audited = useMemo(() => findings ?? runRules(config), [config, findings]);
  useEffect(() => {
    setDraft(cloneRules(appliedCustom));
    setError("");
    setSaved(false);
  }, [serialized]);
  const allRules = [...registry, ...appliedCustom.map(rule => ({
    id: rule.id,
    tier: "custom",
    severity: rule.severity,
    fix: rule.fix,
    enabled: rule.enabled,
  }))];
  const visibleRules = filterBySeverity(allRules, severity);
  const visibleFindings = filterBySeverity(audited, severity);
  const updateRule = (index: number, patch: Partial<CustomRule>) => {
    setDraft(old => old.map((rule, i) => i === index ? { ...rule, ...patch } : rule));
    setSaved(false);
  };
  const updateCondition = (index: number, patch: Partial<CustomRule["condition"]>) => {
    setDraft(old => old.map((rule, i) => i === index ? { ...rule, condition: { ...rule.condition, ...patch } } : rule));
    setSaved(false);
  };
  const addRule = () => {
    if (draft.length >= 16) return;
    setDraft(old => [...old, newRule(nextRuleId(old))]);
    setSaved(false);
  };
  const cloneRule = (index: number) => {
    if (draft.length >= 16) return;
    setDraft(old => {
      const copy = cloneRules([old[index]])[0];
      copy.id = nextRuleId(old);
      return [...old, copy];
    });
    setSaved(false);
  };
  const applyRules = () => {
    try {
      const valid = validateCustomRules(draft);
      if (!onChange) throw Error("Редактор доступен только для чтения");
      onChange({ ...config, rules: { ...config.rules, custom: valid } });
      setDraft(valid);
      setError("");
      setSaved(true);
    } catch (reason) {
      setSaved(false);
      setError(reason instanceof Error ? reason.message : "Custom Rules не прошли валидацию");
    }
  };
  return <fieldset className="rule-editor">
    <legend>Редактор правил 2.0 · визуальный аудитор</legend>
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
            <small>{tierNames[rule.tier] ?? rule.tier}{rule.tier === "core" ? " · read-only" : ""}{"enabled" in rule && !rule.enabled ? " · отключено" : ""}</small>
            <p>{rule.fix}</p>
          </li>)}</ul>}
    {onChange && <section className="rule-editor-custom" aria-label="Редактирование Custom Rules">
      <h4>Custom Rules · contrast DSL v1</h4>
      {draft.length === 0 && <p className="rule-editor-empty">Пользовательских правил нет.</p>}
      <ul className="rule-editor-custom-list">{draft.map((rule, index) =>
        <li key={rule.id} data-rule-id={rule.id} data-severity={rule.severity}>
          <div><b>{rule.id}</b><small>v{rule.version}</small></div>
          <label className="rule-editor-check"><input type="checkbox" checked={rule.enabled}
            onChange={event => updateRule(index, { enabled: event.target.checked })}/> Правило активно</label>
          <div className="rule-editor-fields">
            <label className="rule-editor-field">Критичность
              <select aria-label={"Критичность " + rule.id} value={rule.severity}
                onChange={event => updateRule(index, { severity: event.target.value as Finding["severity"] })}>
                {severities.map(level => <option key={level} value={level}>{level}</option>)}
              </select>
            </label>
            <label className="rule-editor-field">Текст
              <select aria-label={"Текст " + rule.id} value={rule.condition.foreground}
                onChange={event => updateCondition(index, { foreground: event.target.value as CustomRule["condition"]["foreground"] })}>
                {Object.entries(foregroundNames).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
              </select>
            </label>
            <label className="rule-editor-field">Фон
              <select aria-label={"Фон " + rule.id} value={rule.condition.background}
                onChange={event => updateCondition(index, { background: event.target.value as "bg" | "panel" })}>
                <option value="bg">Фон</option><option value="panel">Поверхность</option>
              </select>
            </label>
            <label className="rule-editor-field">Минимальный контраст
              <input aria-label={"Порог " + rule.id} type="number" min={4.5} max={7} step={0.1}
                value={rule.condition.minContrast} onChange={event => updateCondition(index, { minContrast: Number(event.target.value) })}/>
            </label>
          </div>
          <label className="rule-editor-field">Сообщение
            <input aria-label={"Сообщение " + rule.id} value={rule.message} maxLength={160}
              onChange={event => updateRule(index, { message: event.target.value })}/>
          </label>
          <label className="rule-editor-field">Декларативное исправление
            <input aria-label={"Исправление " + rule.id} value={rule.fix} maxLength={200}
              onChange={event => updateRule(index, { fix: event.target.value })}/>
          </label>
          <div className="rule-editor-actions">
            <button type="button" disabled={draft.length >= 16} onClick={() => cloneRule(index)}>Клонировать</button>
            <button type="button" onClick={() => { setDraft(old => old.filter((_, i) => i !== index)); setSaved(false); }}>Удалить</button>
          </div>
        </li>)}</ul>
      <div className="rule-editor-actions">
        <button type="button" disabled={draft.length >= 16} onClick={addRule}>Добавить правило</button>
        <button type="button" onClick={() => { setDraft(cloneRules(appliedCustom)); setError(""); setSaved(false); }}>Сбросить черновик</button>
        <button type="button" onClick={applyRules}>Сохранить Custom Rules</button>
      </div>
      {error && <p role="alert" className="rule-editor-error">{error}</p>}
      {saved && <p role="status" className="rule-editor-note">Custom Rules обновлены в черновике. Запустите аудит перед применением темы.</p>}
    </section>}
    <h4>Результаты аудита</h4>
    {visibleFindings.length === 0
      ? <p className="rule-editor-empty">Нет нарушений с выбранной критичностью.</p>
      : <ul className="rule-editor-list rule-editor-findings">{visibleFindings.map((finding, index) =>
          <li key={finding.id + ":" + index} data-severity={finding.severity}>
            <div><b>{finding.id}</b><span className={"rule-severity " + finding.severity.toLowerCase()}>{finding.severity}</span></div>
            <p>{finding.message}</p>
          </li>)}</ul>}
    <p className="rule-editor-note">Core Rules доступны только для чтения и всегда выполняются. Custom Rules используют ограниченный contrast DSL: версии, стабильные ID, типизированные условия и declarative fixes; произвольный код не выполняется.</p>
  </fieldset>;
}
