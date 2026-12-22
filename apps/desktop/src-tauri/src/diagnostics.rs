use crate::host::Host;
use crate::local_inference;
use drm_composition::{CoreReply, CoreResult};
use drm_contracts::{
    dto::{Command, OperationRequest},
    CONTRACT_VERSION,
};
use std::path::PathBuf;

pub(crate) fn self_check() -> Result<(), String> {
    // Atomically claim a private directory, including across simultaneous checks.
    let mut index = 0u32;
    let dir = loop {
        let path = std::env::temp_dir().join(format!("drm-self-check-{}-{index}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                index = index.checked_add(1).ok_or("self-check directories exhausted")?;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let result = check_history_database(dir.join("history.sqlite3"));
    let cleanup = std::fs::remove_dir_all(dir).map_err(|e| e.to_string());
    result.and(cleanup)
}

fn check_history_database(path: PathBuf) -> Result<(), String> {
    let host = Host::new()?;
    host.0.lock().map_err(|_| "core unavailable")?.activate_storage(path.clone())
        .map_err(|e| format!("{e:?}"))?;
    let status = host.status()?;
    if status.state != "ready" || status.model_required || status.inference_available {
        return Err("unexpected bootstrap state".into());
    }
    host.hardware()?;
    if host.history("missing".into(), 10, None).is_ok() {
        return Err("missing session unexpectedly exists".into());
    }
    host.touch_session("second")?;
    host.touch_session("self-check")?;
    if host.0.lock().map_err(|_| "core unavailable")?.list_process_sessions()
        .map_err(|e| format!("{e:?}"))? != vec!["second".to_owned(), "self-check".to_owned()] {
        return Err("owned session listing mismatch".into());
    }
    // Owned sessions are authorized only for the current process account.
    if !host.history("second".into(), 10, None)?.is_empty() {
        return Err("unexpected second session history".into());
    }
    let history = host.history("self-check".into(), 10, None)?;
    if !history.is_empty() {
        return Err("unexpected self-check history".into());
    }
    host.stop()?;
    drop(host);
    let reopened = Host::new()?;
    reopened.0.lock().map_err(|_| "core unavailable")?.activate_storage(path)
        .map_err(|e| format!("{e:?}"))?;
    // Ownership persists across reopen; grants are request-local.
    for session in ["second", "self-check"] {
        if !reopened.history(session.into(), 10, None)?.is_empty() {
            return Err("unexpected reopened history".into());
        }
    }
    if reopened.history("missing".into(), 10, None).is_ok() {
        return Err("missing session unexpectedly exists after reopen".into());
    }
    for (session, limit) in [("", 10), ("self-check", 0), ("self-check", 1025), ("bad\nname", 10)] {
        if reopened.history(session.into(), limit, None).is_ok() {
            return Err("invalid history request accepted".into());
        }
    }
    reopened.stop()?;
    Ok(())
}

pub(crate) fn installed_product_acceptance(model: PathBuf) -> Result<String, String> {
    let mut index = 0u32;
    let dir = loop {
        let path = std::env::temp_dir().join(format!("drm-product-check-{}-{index}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                index = index.checked_add(1).ok_or("acceptance directories exhausted")?;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let result = (|| -> Result<String, String> {
        let database = dir.join("history.sqlite3");
        let host = Host::new()?;
        host.0.lock().map_err(|_| "core unavailable")?.activate_storage(database.clone())
            .map_err(|e| format!("{e:?}"))?;
        host.touch_session("product-acceptance")?;
        let records = local_inference::verify_installed_cpu(&host.0, &model)?;
        host.stop()?;
        drop(host);

        let reopened = Host::new()?;
        reopened.0.lock().map_err(|_| "core unavailable")?.activate_storage(database)
            .map_err(|e| format!("{e:?}"))?;
        let history = reopened.history("product-acceptance".into(), 10, None)?;
        if history.len() != records.len() { return Err("SQLite history count after restart mismatch".into()); }
        for (generation_id, text, state) in &records {
            if !history.iter().any(|entry| {
                &entry.generation_id == generation_id && entry.state.as_str() == state.as_str()
            }) {
                return Err("SQLite history state mismatch".into());
            }
            let request = OperationRequest {
                contract_version: CONTRACT_VERSION.into(),
                operation_id: "accept-read".into(),
                request: Command::ReadGeneration(drm_contracts::dto::ReadGenerationParams {
                    generation_id: generation_id.clone(),
                }),
            };
            let record = match reopened.0.lock().map_err(|_| "core unavailable")?
                .submit_process_generation(request).map_err(|e| format!("SQLite read: {e:?}"))? {
                CoreReply::Completed(CoreResult::HistoricalGeneration(record)) => record,
                _ => return Err("SQLite record missing after restart".into()),
            };
            if &record.text != text || record.prompt != "Once upon a time"
                || format!("{:?}", record.state).to_ascii_lowercase() != *state {
                return Err("SQLite durable content mismatch".into());
            }
        }
        reopened.stop()?;
        Ok(format!("PASS installed_cpu_gguf=1 streaming_fragments=1 stop_ack=1 sqlite_reopen=1 generations={} warm_model_reuse=1", records.len()))
    })();
    let cleanup = std::fs::remove_dir_all(dir).map_err(|e| e.to_string());
    match (result, cleanup) {
        (Ok(summary), Ok(())) => Ok(summary),
        (Err(error), _) => Err(error),
        (_, Err(error)) => Err(error),
    }
}
