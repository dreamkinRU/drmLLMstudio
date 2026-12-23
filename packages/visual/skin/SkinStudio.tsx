import React, { useEffect, useRef, useState } from "react";
import "./SkinStudio.css";
import type { ChangeEvent, CSSProperties } from "react";
import { fresh } from "../runtime.mjs";
import type { Config, Palette, PanelId } from "../runtime.mjs";
import { skinVariables } from "../skin-view.mjs";
import { createSkinSession } from "./session.mjs";
import type { SkinStorage } from "./session.mjs";

/**
 * Host-independent drmSkin Studio preview. Changes remain draft until Apply.
 * The embedding desktop host can persist `onApply`; the editor itself never
 * imports Tauri, calls Core or starts a process.
 * `storage` is captured once at mount; pass a host storage port (for example
 * createBrowserStorage() in a browser entry) to persist the active config and
 * named versions across reloads.
 */
export function SkinStudio({ initial, onApply, storage }: {
  initial?: Config;
  onApply?: (config: Config) => void;
  storage?: SkinStorage;
}) {
  const [session] = useState(() => createSkinSession(initial ?? fresh(), { storage }));
  const [snapshot, setSnapshot] = useState(() => session.current());
  const [error, setError] = useState("");
  const [versionName, setVersionName] = useState("");
  const initialRef = useRef(initial);
  const refresh = () => setSnapshot(session.current());

  useEffect(() => {
    if (initial && initialRef.current !== initial) {
      const prev = JSON.stringify(initialRef.current);
      const next = JSON.stringify(initial);
      if (prev !== next) {
        initialRef.current = initial;
        session.rebase(initial);
        refresh();
      }
    }
  }, [initial, session]);

  const edit = (transform: (draft: Config) => Config) => {
    try { session.edit(transform); refresh(); setError(""); }
    catch (e) { setError(e instanceof Error ? e.message : "Ошибка редактирования"); }
  };
  const changeSkin = (patch: Partial<Config["skin"]>) => edit(d => ({
    ...d, skin: { ...d.skin, ...patch }
  }));
  const changePalette = (key: keyof Palette, value: string) => edit(d => ({
    ...d, skin: { ...d.skin, scheme: "custom", palette: { ...d.skin.palette, [key]: value } }
  }));
  const togglePanel = (id: PanelId, visible: boolean) => edit(d => ({
    ...d, workspace: { ...d.workspace, hidden: visible
      ? d.workspace.hidden.filter(x => x !== id)
      : [...d.workspace.hidden, id] }
  }));
  const movePanelBy = (id: PanelId, delta: -1 | 1) => edit(d => {
    const order = [...d.workspace.order];
    const i = order.indexOf(id), j = i + delta;
    if (i < 0 || j < 0 || j >= order.length) return d;
    [order[i], order[j]] = [order[j], order[i]];
    return { ...d, workspace: { ...d.workspace, order } };
  });
  const saveVersion = () => {
    try { session.saveVersion(versionName); setVersionName(""); refresh(); setError(""); }
    catch (e) { setError(e instanceof Error ? e.message : "Версия не сохранена"); }
  };
  const loadVersion = (name: string) => {
    try { session.loadVersion(name); refresh(); setError(""); }
    catch (e) { setError(e instanceof Error ? e.message : "Версия не загружена"); }
  };
  const deleteVersion = (name: string) => {
    try { session.deleteVersion(name); refresh(); setError(""); }
    catch (e) { setError(e instanceof Error ? e.message : "Версия не удалена"); }
  };
  const apply = () => {
    const report = session.apply(initialRef.current);
    if (!report.applied) { setError(report.findings.map(x => x.message).join("; ")); return; }
    refresh(); setError("");
    onApply?.(session.current().active);
  };
  const importTheme = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (file.size > 65536) { setError("Скин превышает 64 КБ"); return; }
    try {
      session.importDraft(await file.text());
      refresh(); setError("");
    } catch (reason) { setError(reason instanceof Error ? reason.message : "Импорт не удался"); }
  };
  const download = () => {
    try {
      const content = session.exportDraft();
      const url = URL.createObjectURL(new Blob([content], {type:"application/json"}));
      const link = document.createElement("a");
      link.href = url; link.download = "theme.drmskin"; document.body.append(link);
      link.click(); link.remove(); window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setError("");
    } catch (reason) { setError(reason instanceof Error ? reason.message : "Экспорт не удался"); }
  };
  const d = snapshot.draft;
  const theme = skinVariables(d) as CSSProperties;
  const panelNames: Record<PanelId, string> = {
    console: "Рабочая консоль", hardware: "Ресурсы", status: "Система", plugins: "Плагины"
  };
  const paletteNames: Record<keyof Palette, string> = {
    bg: "Фон", panel: "Поверхность", text: "Текст", muted: "Вторичный текст",
    accent: "Акцент", ok: "Успех", warn: "Предупреждение", error: "Ошибка"
  };
  return <section className="skin-studio" aria-label="drmSkin Studio">
    <header className="skin-studio-head">
      <div><h2>drmSkin Studio</h2><p>Оформление на живых компонентах — без перезапуска Core</p></div>
      <span className="skin-studio-status">Черновик / {snapshot.active.skin.name}</span>
    </header>
    <div className="skin-studio-grid">
      <div className="skin-studio-editor">
        <label>Имя темы<input value={d.skin.name} maxLength={80}
          onChange={e => changeSkin({name:e.target.value})}/></label>
        <fieldset><legend>Семантические цвета</legend>
          <div className="skin-studio-colors">
            {(Object.keys(d.skin.palette) as (keyof Palette)[]).map(k =>
              <label key={k}><span>{paletteNames[k]}</span>
                <input type="color" value={d.skin.palette[k]} onChange={e => changePalette(k,e.target.value)}/>
                <code>{d.skin.palette[k]}</code></label>)}
          </div>
        </fieldset>
        <fieldset><legend>Типографика и плотность</legend>
          <label>Шрифт<select value={d.skin.font} onChange={e => changeSkin({font:e.target.value as Config["skin"]["font"]})}>
            <option value="system">System / Segoe UI</option><option value="sans">Sans</option>
            <option value="mono">Monospace</option></select></label>
          <label>Размер: {d.skin.fontSize}px<input type="range" min={12} max={22}
            value={d.skin.fontSize} onChange={e => changeSkin({fontSize:Number(e.target.value)})}/></label>
          <label>Плотность<select value={d.skin.density} onChange={e => changeSkin({density:e.target.value as Config["skin"]["density"]})}>
            <option value="compact">Компактная</option><option value="comfortable">Комфортная</option>
            <option value="spacious">Просторная</option></select></label>
          <label><input type="checkbox" checked={d.skin.motion} onChange={e => changeSkin({motion:e.target.checked})}/> Плавные переходы</label>
        </fieldset>
        <fieldset><legend>Панели рабочего пространства</legend>
          {(d.workspace.order).map((id, i) => <div key={id} className="skin-studio-panel-row">
            <label><input type="checkbox"
              disabled={id==="console"} checked={!d.workspace.hidden.includes(id)}
              onChange={e=>togglePanel(id,e.target.checked)}/> {panelNames[id]}</label>
            <span className="skin-studio-panel-actions">
              <button type="button" aria-label={"Переместить выше: "+panelNames[id]}
                disabled={i===0} onClick={()=>movePanelBy(id,-1)}>↑</button>
              <button type="button" aria-label={"Переместить ниже: "+panelNames[id]}
                disabled={i===d.workspace.order.length-1} onClick={()=>movePanelBy(id,1)}>↓</button>
            </span>
          </div>)}
        </fieldset>
        <fieldset><legend>Версии оформления</legend>
          <label>Название версии<input value={versionName} maxLength={80}
            placeholder="Например: Тёмная тема v2"
            onChange={e=>setVersionName(e.target.value)}/></label>
          <div className="skin-studio-actions">
            <button type="button" disabled={!versionName.trim()} onClick={saveVersion}>Сохранить версию</button>
          </div>
          {snapshot.versions.length===0
            ? <p className="skin-studio-note">Сохранённых версий нет.</p>
            : <ul className="skin-studio-versions">{snapshot.versions.map(v=>
                <li key={v.name}>
                  <span>{v.name} <small>· {v.skin}</small></span>
                  <span className="skin-studio-panel-actions">
                    <button type="button" onClick={()=>loadVersion(v.name)}>В черновик</button>
                    <button type="button" onClick={()=>deleteVersion(v.name)}>Удалить</button>
                  </span>
                </li>)}</ul>}
          <p className="skin-studio-note">Версия сохраняет текущий черновик после проверки аудита. Загрузка версии меняет только черновик — примените её кнопкой «Применить».{storage?" Активная тема и версии сохраняются хостом между перезапусками.":""}</p>
        </fieldset>
        <div className="skin-studio-actions">
          <button type="button" onClick={apply}>Применить</button>
          <button type="button" onClick={()=>{session.cancel(); refresh(); setError("");}}>Отменить</button>
          <button type="button" disabled={!snapshot.canRestore}
            onClick={()=>{if(session.restore(initialRef.current)){refresh();onApply?.(session.current().active);setError("");}else setError("Проверьте настройки перед откатом.");}}>Откатить</button>
          <button type="button" onClick={()=>{session.resetDraft();refresh();setError("");}}>Заводская тема</button>
          <button type="button" onClick={download}>Экспорт .drmskin</button>
          <label>Импорт .drmskin<input type="file" accept=".drmskin,.json,application/json" onChange={e=>void importTheme(e)}/></label>
        </div>
        {error && <p role="alert" className="skin-studio-error">{error}</p>}
      </div>
      <div className="skin-studio-preview" style={theme}>
        <header className="skin-studio-preview-head">drmLLMstudio <span>● Ready</span></header>
        <div className="skin-studio-preview-panels">
          {d.workspace.order.filter(id=>!d.workspace.hidden.includes(id)).map(id=>
            <article key={id}><small>{panelNames[id]}</small>
              <strong>{id==="console"?"Чем могу помочь?":id==="hardware"?"GPU · VRAM":id==="status"?"Система готова":"Visual Plugins"}</strong>
              <p>Пример компонента · <em>не реальные показатели</em></p></article>)}
        </div>
        <p>Предпросмотр использует черновик. Рабочее оформление остаётся прежним до применения.</p>
      </div>
    </div>
  </section>;
}
