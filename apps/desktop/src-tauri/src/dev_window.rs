use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

pub(crate) struct DevOptions {
    pub(crate) url: String,
    session: PathBuf,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct DevIsolation {
    pub(crate) appdata: PathBuf,
    pub(crate) local_appdata: PathBuf,
    pub(crate) webview: PathBuf,
}

fn url_parts(value: &str) -> Result<(&str, u16, &str), String> {
    let (host, rest) = value
        .strip_prefix("http://127.0.0.1:")
        .map(|rest| ("127.0.0.1", rest))
        .or_else(|| {
            value
                .strip_prefix("http://[::1]:")
                .map(|rest| ("[::1]", rest))
        })
        .ok_or("DEV URL must use HTTP loopback")?;
    let (port, path) = rest
        .split_once('/')
        .ok_or("DEV URL requires a random prefix")?;
    if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
        return Err("DEV URL has an invalid port".into());
    }
    let parsed = port
        .parse::<u16>()
        .map_err(|_| "DEV URL has an invalid port")?;
    let prefix = path.as_bytes();
    if parsed == 0
        || parsed.to_string() != port
        || prefix.len() != 33
        || prefix[32] != b'/'
        || !prefix[..32]
            .iter()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err(
            "DEV URL requires a canonical port and 32-character lowercase random prefix".into(),
        );
    }
    Ok((host, parsed, path))
}

fn validate_url(value: &str) -> Result<String, String> {
    url_parts(value)?;
    Ok(value.to_owned())
}

fn endpoint_value(url: &str) -> Result<String, String> {
    let (_, port, path) = url_parts(url)?;
    Ok(format!("{{\"port\":{port},\"prefix\":\"/{path}\"}}"))
}

pub(crate) fn from_args(args: &[OsString]) -> Result<Option<DevOptions>, String> {
    let mut url = None;
    let mut session = None;
    let mut index = 1;
    while index < args.len() {
        let argument = args[index].to_str().ok_or("DEV arguments must be UTF-8")?;
        if argument == "--dev-url" || argument == "--dev-session" {
            index += 1;
            let value = args.get(index).ok_or("Missing DEV argument value")?;
            if argument == "--dev-url" {
                if url.is_some() {
                    return Err("Duplicate --dev-url".into());
                }
                url = Some(validate_url(
                    value.to_str().ok_or("DEV URL must be UTF-8")?,
                )?);
            } else {
                if session.is_some() {
                    return Err("Duplicate --dev-session".into());
                }
                session = Some(PathBuf::from(value));
            }
        } else if let Some(value) = argument.strip_prefix("--dev-url=") {
            if url.is_some() {
                return Err("Duplicate --dev-url".into());
            }
            url = Some(validate_url(value)?);
        } else if let Some(value) = argument.strip_prefix("--dev-session=") {
            if session.is_some() {
                return Err("Duplicate --dev-session".into());
            }
            session = Some(PathBuf::from(value));
        }
        index += 1;
    }
    match (url, session) {
        (Some(url), Some(session)) => {
            validate_absolute(&session)
                .map_err(|_| "--dev-session must be a normalized absolute path")?;
            Ok(Some(DevOptions { url, session }))
        }
        (None, None) => Ok(None),
        _ => Err("--dev-url and --dev-session are required together".into()),
    }
}

fn validate_absolute(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
    {
        return Err("DEV paths must be normalized and absolute".into());
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse(metadata: &std::fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

fn reject_reparse(path: &Path, allow_missing: bool) -> Result<(), String> {
    validate_absolute(path)?;
    for ancestor in path.ancestors() {
        match std::fs::symlink_metadata(ancestor) {
            Ok(metadata) if is_reparse(&metadata) => {
                return Err("DEV path contains a symlink, junction or reparse point".into());
            }
            Ok(_) => {}
            Err(error) if allow_missing && error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("DEV path is unavailable".into()),
        }
    }
    Ok(())
}

fn canonical_with_missing(path: &Path) -> Result<PathBuf, String> {
    reject_reparse(path, true)?;
    let mut suffix = Vec::new();
    let mut cursor = path;
    let base = loop {
        match std::fs::canonicalize(cursor) {
            Ok(base) => break base,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let name = cursor
                    .file_name()
                    .ok_or("DEV path has no final component")?;
                suffix.push(name.to_os_string());
                cursor = cursor.parent().ok_or("DEV path has no existing ancestor")?;
            }
            Err(_) => return Err("DEV path is unavailable".into()),
        }
    };
    reject_reparse(&base, false)?;
    let mut resolved = base;
    for name in suffix.iter().rev() {
        resolved.push(name);
    }
    Ok(resolved)
}

fn canonical_directory(path: &Path) -> Result<PathBuf, String> {
    reject_reparse(path, false)?;
    let canonical = std::fs::canonicalize(path).map_err(|_| "DEV directory is unavailable")?;
    reject_reparse(&canonical, false)?;
    if !std::fs::symlink_metadata(&canonical)
        .map_err(|_| "DEV directory is unavailable")?
        .is_dir()
    {
        return Err("DEV path is not a directory".into());
    }
    Ok(canonical)
}

fn direct_child(session: &Path, actual: &Path, name: &str) -> Result<PathBuf, String> {
    let expected = canonical_with_missing(&session.join(name))?;
    let actual = canonical_with_missing(actual)?;
    if expected.parent() != Some(session) || actual != expected {
        return Err("DEV data directory does not match the session".into());
    }
    Ok(expected)
}

fn protected_roots(
    stable_appdata: &Path,
    stable_localappdata: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut roots = Vec::new();
    for (base, names) in [
        (stable_appdata, &["drmLLMstudio", "local.drm.llmstudio"][..]),
        (
            stable_localappdata,
            &["drmLLMstudio", "local.drm.llmstudio"][..],
        ),
    ] {
        reject_reparse(base, true)?;
        for name in names {
            let root = canonical_with_missing(&base.join(name))?;
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    Ok(roots)
}

fn overlaps(left: &Path, right: &Path) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

fn validate_endpoint(session: &Path, url: &str) -> Result<(), String> {
    let endpoint = session.join("endpoint.json");
    reject_reparse(&endpoint, false)?;
    let metadata =
        std::fs::symlink_metadata(&endpoint).map_err(|_| "DEV session endpoint.json is missing")?;
    if !metadata.is_file() || metadata.len() > 256 {
        return Err("DEV session endpoint.json is invalid".into());
    }
    let saved =
        std::fs::read_to_string(&endpoint).map_err(|_| "DEV session endpoint.json is invalid")?;
    if saved.trim() != endpoint_value(url)? {
        return Err("DEV endpoint.json does not bind the exact DEV URL".into());
    }
    Ok(())
}

fn validate_roots(
    session: &Path,
    paths: &[PathBuf],
    stable_appdata: &Path,
    stable_localappdata: &Path,
) -> Result<(), String> {
    for stable in protected_roots(stable_appdata, stable_localappdata)? {
        if overlaps(session, &stable) || paths.iter().any(|path| overlaps(path, &stable)) {
            return Err("DEV and Stable data roots must be distinct".into());
        }
    }
    Ok(())
}

impl DevOptions {
    pub(crate) fn ipc_origin(&self) -> Result<String, String> {
        let (host, port, _) = url_parts(&self.url)?;
        Ok(format!("http://{host}:{port}/"))
    }

    fn validate_isolation(
        &self,
        actual: PathBuf,
        actual_local: PathBuf,
        marker: PathBuf,
        stable_appdata: PathBuf,
        stable_localappdata: PathBuf,
    ) -> Result<DevIsolation, String> {
        let session = canonical_directory(&self.session)?;
        if canonical_directory(&marker)? != session {
            return Err("DEV session marker does not match --dev-session".into());
        }
        validate_endpoint(&session, &self.url)?;
        let appdata = direct_child(&session, &actual, "appdata")?;
        let local_appdata = direct_child(&session, &actual_local, "local")?;
        let webview = canonical_with_missing(&session.join("webview"))?;
        if webview.parent() != Some(session.as_path()) {
            return Err("DEV WebView directory escapes the session".into());
        }
        let paths = [appdata.clone(), local_appdata.clone(), webview.clone()];
        validate_roots(&session, &paths, &stable_appdata, &stable_localappdata)?;

        for path in &paths {
            reject_reparse(path, true)?;
            std::fs::create_dir_all(path).map_err(|_| "DEV data directory is unavailable")?;
        }
        let appdata = canonical_directory(&appdata)?;
        let local_appdata = canonical_directory(&local_appdata)?;
        let webview = canonical_directory(&webview)?;
        if appdata.parent() != Some(session.as_path())
            || local_appdata.parent() != Some(session.as_path())
            || webview.parent() != Some(session.as_path())
            || canonical_directory(&actual)? != appdata
            || canonical_directory(&actual_local)? != local_appdata
            || canonical_directory(&marker)? != session
        {
            return Err("DEV canonical containment failed".into());
        }
        validate_endpoint(&session, &self.url)?;
        let paths = [appdata.clone(), local_appdata.clone(), webview.clone()];
        validate_roots(&session, &paths, &stable_appdata, &stable_localappdata)?;
        Ok(DevIsolation {
            appdata,
            local_appdata,
            webview,
        })
    }

    #[allow(dead_code)]
    pub(crate) fn isolate(&self) -> Result<DevIsolation, String> {
        let actual = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or("APPDATA must point to the DEV session")?;
        let actual_local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or("LOCALAPPDATA must point to the DEV session")?;
        let marker = std::env::var_os("DRM_LLMSTUDIO_DEV_SESSION")
            .map(PathBuf::from)
            .ok_or("DRM_LLMSTUDIO_DEV_SESSION is required")?;
        let stable_appdata = std::env::var_os("DRM_LLMSTUDIO_STABLE_APPDATA")
            .map(PathBuf::from)
            .ok_or("DRM_LLMSTUDIO_STABLE_APPDATA is required")?;
        let stable_localappdata = std::env::var_os("DRM_LLMSTUDIO_STABLE_LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or("DRM_LLMSTUDIO_STABLE_LOCALAPPDATA is required")?;
        self.validate_isolation(
            actual,
            actual_local,
            marker,
            stable_appdata,
            stable_localappdata,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{endpoint_value, from_args, validate_url, DevOptions};
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(1);

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    fn temp() -> PathBuf {
        std::env::temp_dir().join(format!(
            "drm-dev-window-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn url(prefix: char) -> String {
        format!("http://127.0.0.1:4321/{}/", prefix.to_string().repeat(32))
    }

    fn make_options(session: &Path, value: &str) -> DevOptions {
        DevOptions {
            url: value.to_owned(),
            session: session.to_path_buf(),
        }
    }

    fn validate(
        options: &DevOptions,
        session: &Path,
        stable: &Path,
    ) -> Result<super::DevIsolation, String> {
        options.validate_isolation(
            session.join("appdata"),
            session.join("local"),
            session.to_path_buf(),
            stable.join("roaming"),
            stable.join("local"),
        )
    }

    #[test]
    fn accepts_only_loopback_with_random_prefix() {
        let value = url('a');
        assert_eq!(validate_url(&value).unwrap(), value);
        assert_eq!(
            make_options(&temp(), &value).ipc_origin().unwrap(),
            "http://127.0.0.1:4321/"
        );
        for value in [
            "https://127.0.0.1:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://localhost:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://127.0.0.1:4321/short/",
            "http://127.0.0.1:4321/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA/",
            "http://127.0.0.1:0/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://127.0.0.1:04321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://127.0.0.1:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/?x=1",
        ] {
            assert!(validate_url(value).is_err(), "accepted {value}");
        }
    }

    #[test]
    fn requires_url_and_absolute_session_together() {
        let value = url('b');
        let session = temp();
        let session = session.to_string_lossy().to_string();
        let parsed = from_args(&args(&[
            "drm",
            "--dev-url",
            &value,
            "--dev-session",
            &session,
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(parsed.url, value);
        assert!(from_args(&args(&["drm", "--dev-url", &value])).is_err());
        assert!(from_args(&args(&["drm", "--dev-session", &session])).is_err());
        assert!(from_args(&args(&[
            "drm",
            "--dev-url",
            &value,
            "--dev-session",
            "relative"
        ]))
        .is_err());
        assert!(from_args(&args(&["drm"])).unwrap().is_none());
    }

    #[test]
    fn isolation_creates_only_contained_directories_and_binds_endpoint() {
        let root = temp();
        let session = root.join("session");
        let stable = root.join("stable");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::create_dir_all(&stable).unwrap();
        let value = url('c');
        std::fs::write(
            session.join("endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        let options = make_options(&session, &value);
        let isolated = validate(&options, &session, &stable).unwrap();
        assert_eq!(
            isolated.appdata,
            std::fs::canonicalize(session.join("appdata")).unwrap()
        );
        assert_eq!(
            isolated.local_appdata,
            std::fs::canonicalize(session.join("local")).unwrap()
        );
        assert_eq!(
            isolated.webview,
            std::fs::canonicalize(session.join("webview")).unwrap()
        );
        assert!(!stable.join("roaming/drmLLMstudio").exists());
        assert!(validate(&make_options(&session, &url('d')), &session, &stable).is_err());
        assert!(options
            .validate_isolation(
                root.clone(),
                session.join("local"),
                session.clone(),
                stable.join("roaming"),
                stable.join("local"),
            )
            .is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn isolation_rejects_stable_root_containment() {
        let root = temp();
        let stable = root.join("stable");
        let session = stable.join("drmLLMstudio/session");
        std::fs::create_dir_all(&session).unwrap();
        let value = url('e');
        std::fs::write(
            session.join("endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        let options = make_options(&session, &value);
        assert!(options
            .validate_isolation(
                session.join("appdata"),
                session.join("local"),
                session.clone(),
                stable.clone(),
                root.join("local"),
            )
            .is_err());
        assert!(!session.join("appdata").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn isolation_rejects_symlink_appdata_and_ancestors_before_creation() {
        use std::os::unix::fs::symlink;

        let root = temp();
        let session = root.join("session");
        let stable = root.join("stable");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::create_dir_all(&stable).unwrap();
        let value = url('f');
        std::fs::write(
            session.join("endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        let escaping = root.join("escaping/appdata");
        symlink(&escaping, session.join("appdata")).unwrap();
        let options = make_options(&session, &value);
        assert!(validate(&options, &session, &stable).is_err());
        assert!(!escaping.exists());
        std::fs::remove_dir_all(session.join("appdata")).unwrap();

        let actual = root.join("actual");
        let linked = root.join("linked");
        std::fs::create_dir_all(actual.join("session")).unwrap();
        std::fs::write(
            actual.join("session/endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        symlink(&actual, &linked).unwrap();
        assert!(validate(
            &make_options(&linked.join("session"), &value),
            &linked.join("session"),
            &stable
        )
        .is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn isolation_rejects_junction_appdata_and_ancestors_before_creation() {
        let root = temp();
        let session = root.join("session");
        let stable = root.join("stable");
        let target = root.join("stable-target");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::create_dir_all(&stable).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        let value = url('g');
        std::fs::write(
            session.join("endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(session.join("appdata"))
            .arg(&target)
            .status()
            .unwrap();
        assert!(status.success());
        let options = make_options(&session, &value);
        assert!(validate(&options, &session, &stable).is_err());
        assert!(!target.join("drmLLMstudio").exists());
        std::fs::remove_dir_all(session.join("appdata")).unwrap();

        let actual = root.join("actual");
        let linked = root.join("linked");
        std::fs::create_dir_all(actual.join("session")).unwrap();
        std::fs::write(
            actual.join("session/endpoint.json"),
            endpoint_value(&value).unwrap(),
        )
        .unwrap();
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(&linked)
            .arg(&actual)
            .status()
            .unwrap();
        assert!(status.success());
        assert!(validate(
            &make_options(&linked.join("session"), &value),
            &linked.join("session"),
            &stable
        )
        .is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
