use drm_obs::{AlertCheck, AlertRule, MetricsSnapshot, ObsEvent, ObsStore};
use serde::Serialize;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct ObsState {
    pub(crate) store: ObsStore,
    pub(crate) rules: Mutex<Vec<AlertRule>>,
}

pub(crate) type SharedObs = Arc<ObsState>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ObsSnapshot {
    metrics: MetricsSnapshot,
    alerts: AlertCheck,
    events: Vec<ObsEvent>,
}

#[tauri::command]
pub(crate) fn read_obs_snapshot(
    obs: tauri::State<'_, SharedObs>,
    event_limit: Option<u32>,
) -> Result<ObsSnapshot, String> {
    let store = &obs.store;
    let metrics = store.snapshot().map_err(|e| format!("{e:?}"))?;
    let rules = obs.rules.lock().map_err(|e| e.to_string())?.clone();
    let alerts = drm_obs::check_alerts(store, &rules).map_err(|e| format!("{e:?}"))?;
    let events = store
        .events(event_limit.unwrap_or(100).min(1000) as usize)
        .map_err(|e| format!("{e:?}"))?;
    Ok(ObsSnapshot {
        metrics,
        alerts,
        events,
    })
}

#[tauri::command]
pub(crate) fn emit_obs_event(
    obs: tauri::State<'_, SharedObs>,
    kind: String,
    message: String,
    level: String,
) -> Result<u64, String> {
    let level = level.parse().map_err(|_| "invalid level".to_string())?;
    let event = obs
        .store
        .emit(&kind, &message, level, None, Default::default())
        .map_err(|e| format!("{e:?}"))?;
    Ok(event.seq)
}
