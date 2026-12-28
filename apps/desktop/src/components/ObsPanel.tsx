import { useCallback, useEffect, useState } from "react";
import {
  emitObsEvent,
  readObsSnapshot,
  type ActiveAlert,
  type ObsSnapshot,
} from "../adapters/obs";

function formatTs(ms: number): string {
  return new Date(ms).toLocaleTimeString("ru-RU");
}

function AlertRow({ alert }: { alert: ActiveAlert }) {
  return (
    <li className={"event " + (alert.severity === "critical" ? "error" : "warning")}>
      <b>{alert.name}</b>
      {alert.builtin && <small> builtin</small>}
      <small>
        {alert.metric} {alert.op} {alert.threshold} → сейчас {alert.value.toFixed(2)} (
        {alert.severity})
      </small>
    </li>
  );
}

export function ObsPanel() {
  const [snapshot, setSnapshot] = useState<ObsSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setSnapshot(await readObsSnapshot(200));
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void emitObsEvent("obs.panel", "Панель наблюдаемости открыта", "info").catch(() => {});
    void load();
    const timer = setInterval(() => void load(), 5000);
    return () => clearInterval(timer);
  }, [load]);

  const counters = Object.entries(snapshot?.metrics.counters ?? {});
  const gauges = Object.entries(snapshot?.metrics.gauges ?? {});

  return (
    <>
      <div className="panel-grid">
        <section className="panel" aria-label="Метрики наблюдаемости">
          <div className="section-title">
            <h2>Метрики</h2>
            <button type="button" onClick={() => void load()} disabled={busy}>
              {busy ? "Обновление…" : "Обновить"}
            </button>
          </div>
          <div className="panel-body">
            {snapshot === null ? (
              <p className="muted">{error ?? "Загрузка…"}</p>
            ) : (
              <>
                <p className="muted">
                  Uptime {snapshot.metrics.uptimeSec} с · событий в буфере{" "}
                  {snapshot.metrics.eventsLen} · алерт-правил проверено{" "}
                  {snapshot.alerts.checked}
                </p>
                {counters.length === 0 && gauges.length === 0 ? (
                  <p className="muted">Счётчиков и gauges пока нет — события пишутся в журнал ниже.</p>
                ) : (
                  <dl>
                    {counters.map(([k, v]) => (
                      <div key={"c" + k} style={{ display: "contents" }}>
                        <dt>{k}</dt>
                        <dd>{v}</dd>
                      </div>
                    ))}
                    {gauges.map(([k, v]) => (
                      <div key={"g" + k} style={{ display: "contents" }}>
                        <dt>{k}</dt>
                        <dd>{v.toFixed(2)}</dd>
                      </div>
                    ))}
                  </dl>
                )}
              </>
            )}
          </div>
        </section>

        <section className="panel" aria-label="Активные алерты">
          <div className="section-title">
            <h2>Алерты</h2>
            <span className="chip">{snapshot?.alerts.active.length ?? 0} активных</span>
          </div>
          <div className="panel-body">
            {snapshot === null || snapshot.alerts.active.length === 0 ? (
              <p className="muted">Активных алертов нет.</p>
            ) : (
              <ul>
                {snapshot.alerts.active.map((a) => (
                  <AlertRow key={a.metric + a.name} alert={a} />
                ))}
              </ul>
            )}
          </div>
        </section>
      </div>

      <section className="panel" aria-label="Журнал событий" style={{ marginTop: 10 }}>
        <div className="section-title">
          <h2>События</h2>
          <span className="chip">новые сверху</span>
        </div>
        <div className="panel-body">
          {snapshot === null || snapshot.events.length === 0 ? (
            <p className="muted">Событий пока нет.</p>
          ) : (
            <ul className="event-log" style={{ listStyle: "none", padding: 0 }}>
              {snapshot.events.map((ev) => (
                <li key={ev.seq} className={ev.level === "error" ? "error" : ev.level === "warn" ? "warning" : ""}>
                  <time>{formatTs(ev.tsUnixMs)}</time>{" "}
                  <b>#{ev.seq}</b> [{ev.kind}] {ev.message}
                  {ev.correlationId && <small> · {ev.correlationId}</small>}
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>
    </>
  );
}
