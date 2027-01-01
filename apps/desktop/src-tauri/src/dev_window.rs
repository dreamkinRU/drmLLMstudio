use std::ffi::OsString;
use std::path::PathBuf;

pub(crate) struct DevOptions {
    pub(crate) url: String,
    session: PathBuf,
}

fn validate_url(value: &str) -> Result<String, String> {
    let rest = value
        .strip_prefix("http://127.0.0.1:")
        .or_else(|| value.strip_prefix("http://[::1]:"))
        .ok_or("DEV URL must use HTTP loopback")?;
    let (port, path) = rest.split_once('/').ok_or("DEV URL requires a random prefix")?;
    if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
        return Err("DEV URL has an invalid port".into());
    }
    let port = port.parse::<u16>().map_err(|_| "DEV URL has an invalid port")?;
    let prefix = path.as_bytes();
    if port == 0 || prefix.len() != 33 || prefix[32] != b'/' ||
        !prefix[..32].iter().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err("DEV URL requires a 32-character lowercase random prefix".into());
    }
    Ok(value.to_owned())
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
                if url.is_some() { return Err("Duplicate --dev-url".into()); }
                url = Some(validate_url(value.to_str().ok_or("DEV URL must be UTF-8")?)?);
            } else {
                if session.is_some() { return Err("Duplicate --dev-session".into()); }
                session = Some(PathBuf::from(value));
            }
        } else if let Some(value) = argument.strip_prefix("--dev-url=") {
            if url.is_some() { return Err("Duplicate --dev-url".into()); }
            url = Some(validate_url(value)?);
        } else if let Some(value) = argument.strip_prefix("--dev-session=") {
            if session.is_some() { return Err("Duplicate --dev-session".into()); }
            session = Some(PathBuf::from(value));
        }
        index += 1;
    }
    match (url, session) {
        (Some(url), Some(session)) => {
            if !session.is_absolute() { return Err("--dev-session must be absolute".into()); }
            Ok(Some(DevOptions { url, session }))
        }
        (None, None) => Ok(None),
        _ => Err("--dev-url and --dev-session are required together".into()),
    }
}

impl DevOptions {
    fn validate_isolation(&self, actual: PathBuf, marker: PathBuf) -> Result<(), String> {
        let session = std::fs::canonicalize(&self.session)
            .map_err(|_| "DEV session directory is unavailable")?;
        if !session.join("endpoint.json").is_file() {
            return Err("DEV session endpoint.json is missing".into());
        }
        let expected = session.join("appdata");
        std::fs::create_dir_all(&expected).map_err(|_| "DEV appdata directory is unavailable")?;
        let actual = std::fs::canonicalize(actual).map_err(|_| "APPDATA must point to the DEV session")?;
        if actual != std::fs::canonicalize(&expected).map_err(|_| "DEV appdata is unavailable")? {
            return Err("APPDATA does not match the DEV session".into());
        }
        if std::fs::canonicalize(marker).map_err(|_| "DEV session marker is invalid")? != session {
            return Err("DEV session marker does not match --dev-session".into());
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub(crate) fn isolate(&self) -> Result<(), String> {
        let actual = std::env::var_os("APPDATA").map(PathBuf::from)
            .ok_or("APPDATA must point to the DEV session")?;
        let marker = std::env::var_os("DRM_LLMSTUDIO_DEV_SESSION").map(PathBuf::from)
            .ok_or("DRM_LLMSTUDIO_DEV_SESSION is required")?;
        self.validate_isolation(actual, marker)
    }
}

#[cfg(test)]
mod tests {
    use super::{from_args, validate_url, DevOptions};
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn accepts_only_loopback_with_random_prefix() {
        let url = format!("http://127.0.0.1:4321/{}/", "a".repeat(32));
        assert_eq!(validate_url(&url).unwrap(), url);
        for value in [
            "https://127.0.0.1:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://localhost:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://127.0.0.1:4321/short/",
            "http://127.0.0.1:4321/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA/",
            "http://127.0.0.1:0/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "http://127.0.0.1:4321/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/?x=1",
        ] {
            assert!(validate_url(value).is_err(), "accepted {value}");
        }
    }

    #[test]
    fn requires_url_and_absolute_session_together() {
        let url = format!("http://127.0.0.1:4321/{}/", "b".repeat(32));
        let parsed = from_args(&args(&["drm", "--dev-url", &url, "--dev-session", "/tmp/dev"])).unwrap().unwrap();
        assert_eq!(parsed.url, url);
        assert!(from_args(&args(&["drm", "--dev-url", &url])).is_err());
        assert!(from_args(&args(&["drm", "--dev-session", "/tmp/dev"])).is_err());
        assert!(from_args(&args(&["drm", "--dev-url", &url, "--dev-session", "relative"])).is_err());
        assert!(from_args(&args(&["drm"])).unwrap().is_none());
    }

    #[test]
    fn isolation_rejects_appdata_and_marker_mismatch() {
        let root = std::env::temp_dir().join(format!("drm-dev-window-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("appdata")).unwrap();
        std::fs::write(root.join("endpoint.json"), "{}").unwrap();
        let options = DevOptions {
            url: format!("http://127.0.0.1:4321/{}/", "c".repeat(32)),
            session: root.clone(),
        };
        assert!(options.validate_isolation(root.join("appdata"), root.clone()).is_ok());
        assert!(options.validate_isolation(root.clone(), root.clone()).is_err());
        assert!(options.validate_isolation(root.join("appdata"), PathBuf::from("/")).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
