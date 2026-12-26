use reqwest::blocking::{Client, Response};
use reqwest::header::{
    CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE,
};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::{Display, Formatter};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024 * 1024;
const MAX_STAGING_METADATA_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug)]
pub struct DownloadRequest {
    pub url: String,
    pub directory: PathBuf,
    pub file_name: String,
    pub expected_size: u64,
    pub expected_sha256: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DownloadReceipt {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
    pub resumed: bool,
    pub activation_cleanup_error: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DownloadError {
    InvalidSource,
    InvalidDestination,
    DestinationExists,
    InvalidStaging,
    SourceChanged,
    SizeMismatch,
    HashMismatch,
    ResumeUnsupported,
    Cancelled,
    Http(String),
    InvalidResponse(String),
    Io(String),
}

impl Display for DownloadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSource => formatter.write_str("invalid download source"),
            Self::InvalidDestination => formatter.write_str("invalid download destination"),
            Self::DestinationExists => formatter.write_str("download destination already exists"),
            Self::InvalidStaging => formatter.write_str("invalid download staging state"),
            Self::SourceChanged => formatter.write_str("download source changed"),
            Self::SizeMismatch => formatter.write_str("download size mismatch"),
            Self::HashMismatch => formatter.write_str("download SHA-256 mismatch"),
            Self::ResumeUnsupported => formatter.write_str("source does not support safe resume"),
            Self::Cancelled => formatter.write_str("download cancelled"),
            Self::Http(message) => write!(formatter, "download HTTP error: {message}"),
            Self::InvalidResponse(message) => {
                write!(formatter, "invalid download response: {message}")
            }
            Self::Io(message) => write!(formatter, "download I/O error: {message}"),
        }
    }
}

impl std::error::Error for DownloadError {}

#[derive(Clone)]
pub struct DownloadManager {
    client: Client,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StagingMetadata {
    version: u32,
    url: String,
    expected_size: u64,
    expected_sha256: String,
    etag: Option<String>,
    last_modified: Option<String>,
}

struct DownloadPaths {
    final_path: PathBuf,
    part_path: PathBuf,
    metadata_path: PathBuf,
    metadata_tmp_path: PathBuf,
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 15)]));
    }
    output
}

fn io(error: impl Display) -> DownloadError {
    DownloadError::Io(error.to_string())
}

fn cancelled(cancel: &AtomicBool) -> Result<(), DownloadError> {
    if cancel.load(Ordering::Acquire) {
        Err(DownloadError::Cancelled)
    } else {
        Ok(())
    }
}

fn source_url(request: &DownloadRequest) -> Result<Url, DownloadError> {
    if request.url.is_empty()
        || request.url.len() > 2048
        || request.url.chars().any(char::is_control)
    {
        return Err(DownloadError::InvalidSource);
    }
    let url = Url::parse(&request.url).map_err(|_| DownloadError::InvalidSource)?;
    if url.username() != "" || url.password().is_some() || url.fragment().is_some() {
        return Err(DownloadError::InvalidSource);
    }
    let loopback_http = url.scheme() == "http"
        && match url.host_str() {
            Some("localhost") => true,
            Some(host) => host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()),
            None => false,
        };
    if url.scheme() != "https" && !loopback_http {
        return Err(DownloadError::InvalidSource);
    }
    if request.expected_size == 0 || request.expected_size > MAX_DOWNLOAD_BYTES {
        return Err(DownloadError::InvalidSource);
    }
    Ok(url)
}

fn download_paths(request: &DownloadRequest) -> Result<DownloadPaths, DownloadError> {
    if !request.directory.is_absolute()
        || request.file_name.is_empty()
        || request.file_name.len() > 128
        || request.file_name.starts_with('.')
        || request
            .file_name
            .chars()
            .any(|character| character.is_control() || matches!(character, '/' | '\\'))
        || matches!(request.file_name.as_str(), "." | "..")
    {
        return Err(DownloadError::InvalidDestination);
    }
    let metadata = std::fs::symlink_metadata(&request.directory).map_err(io)?;
    if !metadata.file_type().is_dir() {
        return Err(DownloadError::InvalidDestination);
    }
    let part_name = format!(".{}.part", request.file_name);
    let metadata_name = format!(".{}.download.json", request.file_name);
    let tmp_name = format!(".{}.download.json.tmp", request.file_name);
    Ok(DownloadPaths {
        final_path: request.directory.join(&request.file_name),
        part_path: request.directory.join(part_name),
        metadata_path: request.directory.join(metadata_name),
        metadata_tmp_path: request.directory.join(tmp_name),
    })
}

fn regular_file(path: &Path) -> Result<bool, DownloadError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(true),
        Ok(_) => Err(DownloadError::InvalidStaging),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io(error)),
    }
}

fn read_staging_metadata(path: &Path) -> Result<StagingMetadata, DownloadError> {
    if !regular_file(path)? {
        return Err(DownloadError::InvalidStaging);
    }
    let metadata = std::fs::symlink_metadata(path).map_err(io)?;
    if metadata.len() > MAX_STAGING_METADATA_BYTES {
        return Err(DownloadError::InvalidStaging);
    }
    let raw = std::fs::read(path).map_err(io)?;
    serde_json::from_slice(&raw).map_err(|_| DownloadError::InvalidStaging)
}

fn write_staging_metadata(
    paths: &DownloadPaths,
    metadata: &StagingMetadata,
) -> Result<(), DownloadError> {
    if regular_file(&paths.metadata_tmp_path)? {
        return Err(DownloadError::InvalidStaging);
    }
    if std::fs::symlink_metadata(&paths.metadata_path)
        .is_ok_and(|metadata| !metadata.file_type().is_file())
    {
        return Err(DownloadError::InvalidStaging);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&paths.metadata_tmp_path)
        .map_err(io)?;
    serde_json::to_writer(&mut file, metadata).map_err(io)?;
    file.sync_all().map_err(io)?;
    drop(file);
    std::fs::rename(&paths.metadata_tmp_path, &paths.metadata_path).map_err(io)
}

fn metadata_for(request: &DownloadRequest, url: &Url) -> StagingMetadata {
    StagingMetadata {
        version: 1,
        url: url.to_string(),
        expected_size: request.expected_size,
        expected_sha256: hex(&request.expected_sha256),
        etag: None,
        last_modified: None,
    }
}

fn validate_metadata(
    request: &DownloadRequest,
    url: &Url,
    metadata: &StagingMetadata,
) -> Result<(), DownloadError> {
    if metadata.version != 1 {
        return Err(DownloadError::InvalidStaging);
    }
    if metadata.url != url.to_string()
        || metadata.expected_size != request.expected_size
        || metadata.expected_sha256 != hex(&request.expected_sha256)
    {
        return Err(DownloadError::SourceChanged);
    }
    Ok(())
}

fn header_text(response: &Response, name: reqwest::header::HeaderName) -> Option<String> {
    let value = response.headers().get(name)?.to_str().ok()?.trim();
    (!value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}

fn strong_etag(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.starts_with("W/") && value.starts_with('"') && value.ends_with('"'))
}

fn resume_validator(metadata: &StagingMetadata) -> Option<String> {
    strong_etag(metadata.etag.as_deref())
        .map(str::to_owned)
        .or_else(|| metadata.last_modified.clone())
}

fn validate_response_source(response: &Response, url: &Url) -> Result<(), DownloadError> {
    if response.url() != url {
        return Err(DownloadError::SourceChanged);
    }
    if response
        .headers()
        .get(CONTENT_ENCODING)
        .is_some_and(|value| value.to_str().ok() != Some("identity"))
    {
        return Err(DownloadError::InvalidResponse("content encoding".into()));
    }
    Ok(())
}

fn content_length(response: &Response) -> Result<Option<u64>, DownloadError> {
    response
        .headers()
        .get(CONTENT_LENGTH)
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or_else(|| DownloadError::InvalidResponse("content-length".into()))
        })
        .transpose()
}

fn validate_content_range(
    response: &Response,
    offset: u64,
    expected_size: u64,
) -> Result<(), DownloadError> {
    let value = response
        .headers()
        .get(CONTENT_RANGE)
        .ok_or_else(|| DownloadError::InvalidResponse("missing content-range".into()))?
        .to_str()
        .map_err(|_| DownloadError::InvalidResponse("content-range".into()))?;
    let range = value
        .strip_prefix("bytes ")
        .ok_or_else(|| DownloadError::InvalidResponse("content-range".into()))?;
    let (range, total) = range
        .split_once('/')
        .ok_or_else(|| DownloadError::InvalidResponse("content-range".into()))?;
    let (start, end) = range
        .split_once('-')
        .ok_or_else(|| DownloadError::InvalidResponse("content-range".into()))?;
    let start = start
        .parse::<u64>()
        .map_err(|_| DownloadError::InvalidResponse("content-range".into()))?;
    let end = end
        .parse::<u64>()
        .map_err(|_| DownloadError::InvalidResponse("content-range".into()))?;
    let total = total
        .parse::<u64>()
        .map_err(|_| DownloadError::InvalidResponse("content-range".into()))?;
    if start != offset
        || end
            != expected_size
                .checked_sub(1)
                .ok_or(DownloadError::SizeMismatch)?
        || total != expected_size
        || end < start
    {
        return Err(DownloadError::InvalidResponse(
            "content-range mismatch".into(),
        ));
    }
    if content_length(response)? != Some(expected_size - offset) {
        return Err(DownloadError::SizeMismatch);
    }
    Ok(())
}

fn validate_resume_validators(
    response: &Response,
    metadata: &StagingMetadata,
) -> Result<(), DownloadError> {
    let etag = header_text(response, ETAG);
    let last_modified = header_text(response, LAST_MODIFIED);
    if strong_etag(metadata.etag.as_deref()).is_some() && etag != metadata.etag {
        return Err(DownloadError::SourceChanged);
    }
    if metadata.last_modified.is_some() && last_modified != metadata.last_modified {
        return Err(DownloadError::SourceChanged);
    }
    Ok(())
}

fn update_validators(response: &Response, metadata: &mut StagingMetadata) {
    metadata.etag = header_text(response, ETAG);
    metadata.last_modified = header_text(response, LAST_MODIFIED);
}

fn verify_file(
    path: &Path,
    request: &DownloadRequest,
    cancel: &AtomicBool,
) -> Result<(), DownloadError> {
    if !regular_file(path)? {
        return Err(DownloadError::InvalidStaging);
    }
    let mut file = File::open(path).map_err(io)?;
    let before = file.metadata().map_err(io)?;
    if before.len() != request.expected_size {
        return Err(DownloadError::SizeMismatch);
    }
    let mut sha = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        cancelled(cancel)?;
        let count = file.read(&mut buffer).map_err(io)?;
        if count == 0 {
            break;
        }
        sha.update(&buffer[..count]);
    }
    cancelled(cancel)?;
    let after = file.metadata().map_err(io)?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err(DownloadError::SourceChanged);
    }
    let actual: [u8; 32] = sha.finalize().into();
    if actual != request.expected_sha256 {
        return Err(DownloadError::HashMismatch);
    }
    Ok(())
}

fn cleanup_activated_staging(paths: &DownloadPaths) -> Option<String> {
    let mut first_error = None;
    for path in [
        &paths.part_path,
        &paths.metadata_path,
        &paths.metadata_tmp_path,
    ] {
        let result = match regular_file(path) {
            Ok(true) => std::fs::remove_file(path).map_err(io),
            Ok(false) => Ok(()),
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            if first_error.is_none() {
                first_error = Some(error.to_string());
            }
        }
    }
    first_error
}

fn activate(
    paths: &DownloadPaths,
    request: &DownloadRequest,
    cancel: &AtomicBool,
    resumed: bool,
) -> Result<DownloadReceipt, DownloadError> {
    verify_file(&paths.part_path, request, cancel)?;
    cancelled(cancel)?;
    if regular_file(&paths.final_path)? {
        return Err(DownloadError::DestinationExists);
    }
    std::fs::hard_link(&paths.part_path, &paths.final_path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            DownloadError::DestinationExists
        } else {
            io(error)
        }
    })?;
    let activation_cleanup_error = cleanup_activated_staging(paths);
    Ok(DownloadReceipt {
        path: paths.final_path.clone(),
        size: request.expected_size,
        sha256: request.expected_sha256,
        resumed,
        activation_cleanup_error,
    })
}

impl DownloadManager {
    pub fn new() -> Result<Self, DownloadError> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| DownloadError::Http(error.to_string()))?;
        Ok(Self { client })
    }

    pub fn download(
        &self,
        request: &DownloadRequest,
        cancel: &AtomicBool,
    ) -> Result<DownloadReceipt, DownloadError> {
        let url = source_url(request)?;
        let paths = download_paths(request)?;
        cancelled(cancel)?;
        if regular_file(&paths.final_path)? {
            return match verify_file(&paths.final_path, request, cancel) {
                Ok(()) => Ok(DownloadReceipt {
                    path: paths.final_path.clone(),
                    size: request.expected_size,
                    sha256: request.expected_sha256,
                    resumed: false,
                    activation_cleanup_error: None,
                }),
                Err(DownloadError::Cancelled) => Err(DownloadError::Cancelled),
                Err(DownloadError::Io(message)) => Err(DownloadError::Io(message)),
                Err(_) => Err(DownloadError::DestinationExists),
            };
        }
        let part_exists = regular_file(&paths.part_path)?;
        let metadata_exists = regular_file(&paths.metadata_path)?;
        if part_exists && !metadata_exists {
            return Err(DownloadError::InvalidStaging);
        }
        let mut metadata = if metadata_exists {
            let metadata = read_staging_metadata(&paths.metadata_path)?;
            validate_metadata(request, &url, &metadata)?;
            metadata
        } else {
            let metadata = metadata_for(request, &url);
            write_staging_metadata(&paths, &metadata)?;
            metadata
        };
        let offset = if part_exists {
            std::fs::symlink_metadata(&paths.part_path)
                .map_err(io)?
                .len()
        } else {
            0
        };
        if offset > request.expected_size {
            return Err(DownloadError::SizeMismatch);
        }
        if offset == request.expected_size {
            return activate(&paths, request, cancel, true);
        }
        let mut builder = self.client.get(url.clone());
        if offset > 0 {
            let validator = resume_validator(&metadata).ok_or(DownloadError::ResumeUnsupported)?;
            builder = builder
                .header(RANGE, format!("bytes={offset}-"))
                .header(IF_RANGE, validator);
        }
        let mut response = builder
            .send()
            .map_err(|error| DownloadError::Http(error.to_string()))?;
        validate_response_source(&response, &url)?;
        if offset > 0 {
            if response.status() == StatusCode::OK {
                validate_resume_validators(&response, &metadata)?;
                return Err(DownloadError::ResumeUnsupported);
            }
            if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
                return Err(DownloadError::SizeMismatch);
            }
            if response.status() != StatusCode::PARTIAL_CONTENT {
                return Err(DownloadError::InvalidResponse(format!(
                    "HTTP {}",
                    response.status()
                )));
            }
            validate_resume_validators(&response, &metadata)?;
            validate_content_range(&response, offset, request.expected_size)?;
        } else {
            if response.status() != StatusCode::OK {
                return Err(DownloadError::InvalidResponse(format!(
                    "HTTP {}",
                    response.status()
                )));
            }
            if let Some(length) = content_length(&response)? {
                if length != request.expected_size {
                    return Err(DownloadError::SizeMismatch);
                }
            }
            update_validators(&response, &mut metadata);
            write_staging_metadata(&paths, &metadata)?;
        }
        cancelled(cancel)?;
        let current_part_exists = regular_file(&paths.part_path)?;
        if current_part_exists {
            if std::fs::symlink_metadata(&paths.part_path)
                .map_err(io)?
                .len()
                != offset
            {
                return Err(DownloadError::SourceChanged);
            }
        } else if offset > 0 {
            return Err(DownloadError::SourceChanged);
        }
        let mut file = if offset > 0 {
            OpenOptions::new()
                .append(true)
                .open(&paths.part_path)
                .map_err(io)?
        } else {
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&paths.part_path)
                .map_err(io)?
        };
        let mut total = offset;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            cancelled(cancel)?;
            let count = response.read(&mut buffer).map_err(io)?;
            cancelled(cancel)?;
            if count == 0 {
                break;
            }
            if total + count as u64 > request.expected_size {
                return Err(DownloadError::SizeMismatch);
            }
            file.write_all(&buffer[..count]).map_err(io)?;
            total += count as u64;
        }
        file.sync_all().map_err(io)?;
        drop(file);
        if total != request.expected_size {
            return Err(DownloadError::SizeMismatch);
        }
        activate(&paths, request, cancel, offset > 0)
    }

    pub fn discard_staging(&self, request: &DownloadRequest) -> Result<(), DownloadError> {
        source_url(request)?;
        let paths = download_paths(request)?;
        for path in [
            &paths.part_path,
            &paths.metadata_path,
            &paths.metadata_tmp_path,
        ] {
            if regular_file(path)? {
                std::fs::remove_file(path).map_err(io)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_reports_cleanup_error_after_verified_publication() {
        let directory = std::env::temp_dir().join(format!(
            "drm-download-activation-cleanup-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let expected_sha256: [u8; 32] = Sha256::digest(b"data").into();
        let request = DownloadRequest {
            url: "https://example.invalid/model.gguf".into(),
            directory: directory.clone(),
            file_name: "model.gguf".into(),
            expected_size: 4,
            expected_sha256,
        };
        let paths = download_paths(&request).unwrap();
        std::fs::write(&paths.part_path, b"data").unwrap();
        std::fs::create_dir(&paths.metadata_path).unwrap();

        let receipt = activate(&paths, &request, &AtomicBool::new(false), false).unwrap();

        assert_eq!(receipt.path, paths.final_path);
        assert_eq!(
            receipt.activation_cleanup_error.as_deref(),
            Some("invalid download staging state")
        );
        assert_eq!(std::fs::read(&paths.final_path).unwrap(), b"data");
        assert!(!paths.part_path.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
