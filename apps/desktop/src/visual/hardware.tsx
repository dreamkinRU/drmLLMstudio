import React from "react";
import type { HardwarePassport as Hardware } from "../../../../packages/contracts/enums.generated";

export const gib = (value:string|null|undefined) => value == null || !Number.isFinite(Number(value)) || Number(value)<0 ? "Неизвестно" : (Number(value)/1073741824).toFixed(2)+" GiB";
export function usage(h:Hardware|null) {
  if (!h || h.ramTotalBytes === null || h.ramAvailableBytes === null) return null;
  const total=Number(h.ramTotalBytes), free=Number(h.ramAvailableBytes);
  return Number.isFinite(total)&&Number.isFinite(free)&&total>0&&free>=0&&free<=total ? (total-free)/total*100 : null;
}
export function HardwareDetails({hardware}:{hardware:Hardware|null}) {
  if(!hardware)return <p className="muted">Аппаратный паспорт ещё не запрошен. Используйте кнопку «Обновить».</p>;
  return <div className="hardware-detail"><dl><dt>CPU</dt><dd>{hardware.cpu??"Неизвестно"} · логических ядер: {hardware.logicalCpus??"—"}</dd><dt>RAM</dt><dd>{gib(hardware.ramAvailableBytes)} доступно / {gib(hardware.ramTotalBytes)}</dd><dt>ОС / архитектура</dt><dd>{hardware.os??"Неизвестно"} / {hardware.architecture}</dd></dl><h3>Графические адаптеры</h3>{hardware.gpus===null?<p className="muted">Данные недоступны</p>:hardware.gpus.length===0?<p>Адаптеры не обнаружены</p>:<ul>{hardware.gpus.map((g,i)=><li key={i}>{g.name} · {gib(g.dedicatedBytes)} выделено{g.software?" · программный адаптер":""}</li>)}</ul>}<p className="muted">Паспорт оборудования, не текущая загрузка GPU/VRAM.</p></div>;
}
