use drm_llm::download::{DownloadError, DownloadManager, DownloadRequest};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

static NEXT: AtomicU64 = AtomicU64::new(1);
type Handler = Box<dyn FnOnce(TcpStream, String) + Send + 'static>;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "drm-download-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn request(&self, url: String, body: &[u8]) -> DownloadRequest {
        DownloadRequest {
            url,
            directory: self.0.clone(),
            file_name: "model.gguf".into(),
            expected_size: body.len() as u64,
            expected_sha256: hash(body),
        }
    }

    fn final_path(&self) -> PathBuf {
        self.0.join("model.gguf")
    }
    fn part_path(&self) -> PathBuf {
        self.0.join(".model.gguf.part")
    }
    fn metadata_path(&self) -> PathBuf {
        self.0.join(".model.gguf.download.json")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct TestServer {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
    join: Option<JoinHandle<()>>,
}

impl TestServer {
    fn finish(mut self) {
        if let Some(join) = self.join.take() {
            join.join().unwrap();
        }
    }
}

fn hash(body: &[u8]) -> [u8; 32] {
    Sha256::digest(body).into()
}

fn read_request(stream: &TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = stream.try_clone().unwrap();
    let mut raw = Vec::new();
    let mut buffer = [0u8; 1024];
    while raw.len() < 16 * 1024 && !raw.windows(4).any(|window| window == b"\r\n\r\n") {
        let count = reader.read(&mut buffer).unwrap();
        if count == 0 {
            break;
        }
        raw.extend(&buffer[..count]);
    }
    String::from_utf8(raw).unwrap()
}

fn spawn_server(handlers: Vec<Handler>) -> TestServer {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);
    let join = std::thread::spawn(move || {
        for handler in handlers {
            let deadline = Instant::now() + Duration::from_secs(10);
            let (stream, _) = loop {
                match listener.accept() {
                    Ok(connection) => break connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            Instant::now() < deadline,
                            "timed out waiting for loopback request"
                        );
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("loopback accept failed: {error}"),
                }
            };
            // On Windows an accepted socket can inherit the listener's non-blocking mode.
            stream.set_nonblocking(false).unwrap();
            let request = read_request(&stream);
            recorded.lock().unwrap().push(request.clone());
            handler(stream, request);
        }
    });
    TestServer {
        url,
        requests,
        join: Some(join),
    }
}

fn close_gracefully(mut stream: TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let mut sink = [0u8; 1024];
    while stream
        .read(&mut sink)
        .map(|count| count > 0)
        .unwrap_or(false)
    {}
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

fn reply(status: u16, body: Vec<u8>, sent: usize, headers: Vec<(&str, String)>) -> Handler {
    let headers: Vec<(String, String)> = headers
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    Box::new(move |mut stream, _| {
        let reason = match status {
            200 => "OK",
            206 => "Partial Content",
            302 => "Found",
            416 => "Range Not Satisfiable",
            _ => "Fixture",
        };
        write!(
            stream,
            "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
            body.len()
        )
        .unwrap();
        for (name, value) in headers {
            write!(stream, "{name}: {value}\r\n").unwrap();
        }
        stream.write_all(b"\r\n").unwrap();
        stream.write_all(&body[..sent]).unwrap();
        stream.flush().unwrap();
        close_gracefully(stream);
    })
}

fn manager() -> DownloadManager {
    DownloadManager::new().unwrap()
}
fn etag(value: &str) -> Vec<(&'static str, String)> {
    vec![("ETag", format!("\"{value}\""))]
}

#[test]
fn verified_download_activates_without_clobbering() {
    let body = b"verified model bytes".to_vec();
    let server = spawn_server(vec![reply(200, body.clone(), body.len(), etag("v1"))]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    let receipt = manager()
        .download(&request, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(receipt.path, directory.final_path());
    assert_eq!(receipt.size, body.len() as u64);
    assert_eq!(receipt.sha256, hash(&body));
    assert!(!receipt.resumed);
    assert_eq!(receipt.activation_cleanup_error, None);
    assert_eq!(std::fs::read(directory.final_path()).unwrap(), body);
    assert!(!directory.part_path().exists());
    assert!(!directory.metadata_path().exists());
    server.finish();

    let cached = manager()
        .download(&request, &AtomicBool::new(false))
        .unwrap();
    assert!(!cached.resumed);
    std::fs::write(directory.final_path(), b"changed").unwrap();
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::DestinationExists)
    );
    assert_eq!(std::fs::read(directory.final_path()).unwrap(), b"changed");
}

#[test]
fn successful_resume_appends_and_verifies_full_hash() {
    let body = (0..4096)
        .map(|value| (value % 251) as u8)
        .collect::<Vec<_>>();
    let split = 1000;
    let server = spawn_server(vec![
        reply(200, body.clone(), split, etag("v1")),
        reply(206, body[split..].to_vec(), body.len() - split, {
            let mut headers = etag("v1");
            headers.push((
                "Content-Range",
                format!("bytes {split}-{}/{}", body.len() - 1, body.len()),
            ));
            headers
        }),
    ]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::Io(_))
    ));
    assert_eq!(std::fs::read(directory.part_path()).unwrap(), body[..split]);
    let receipt = manager()
        .download(&request, &AtomicBool::new(false))
        .unwrap();
    assert!(receipt.resumed);
    assert_eq!(std::fs::read(directory.final_path()).unwrap(), body);
    assert!(!directory.part_path().exists());
    assert!(!directory.metadata_path().exists());
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[1]
        .to_ascii_lowercase()
        .contains(&format!("range: bytes={split}-")));
    assert!(requests[1]
        .to_ascii_lowercase()
        .contains("if-range: \"v1\""));
    drop(requests);
    server.finish();
}

#[test]
fn changed_validator_and_ignored_range_never_append() {
    for changed in [true, false] {
        let body = b"range validation fixture".to_vec();
        let split = 5;
        let second = if changed {
            reply(206, body[split..].to_vec(), body.len() - split, {
                let mut headers = etag("v2");
                headers.push((
                    "Content-Range",
                    format!("bytes {split}-{}/{}", body.len() - 1, body.len()),
                ));
                headers
            })
        } else {
            reply(200, body.clone(), body.len(), etag("v1"))
        };
        let server = spawn_server(vec![reply(200, body.clone(), split, etag("v1")), second]);
        let directory = TempDir::new();
        let request = directory.request(server.url.clone(), &body);
        assert!(matches!(
            manager().download(&request, &AtomicBool::new(false)),
            Err(DownloadError::Io(_))
        ));
        let expected = if changed {
            DownloadError::SourceChanged
        } else {
            DownloadError::ResumeUnsupported
        };
        assert_eq!(
            manager().download(&request, &AtomicBool::new(false)),
            Err(expected)
        );
        assert_eq!(std::fs::read(directory.part_path()).unwrap(), body[..split]);
        assert!(!directory.final_path().exists());
        server.finish();
    }
}

#[test]
fn resume_without_validator_is_rejected_before_network() {
    let body = b"validator required".to_vec();
    let first = spawn_server(vec![reply(200, body.clone(), 4, Vec::new())]);
    let directory = TempDir::new();
    let request = directory.request(first.url.clone(), &body);
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::Io(_))
    ));
    first.finish();
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::ResumeUnsupported)
    );
    assert_eq!(std::fs::read(directory.part_path()).unwrap(), body[..4]);
}

#[test]
fn wrong_content_range_and_staging_url_are_rejected() {
    let body = b"content range fixture".to_vec();
    let split = 5;
    let server = spawn_server(vec![
        reply(200, body.clone(), split, etag("v1")),
        reply(206, body[split..].to_vec(), body.len() - split, {
            let mut headers = etag("v1");
            headers.push((
                "Content-Range",
                format!("bytes {}-{}/{}", split + 1, body.len() - 1, body.len()),
            ));
            headers
        }),
    ]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::Io(_))
    ));
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::InvalidResponse(_))
    ));
    assert_eq!(std::fs::read(directory.part_path()).unwrap(), body[..split]);
    server.finish();

    let server = spawn_server(vec![reply(200, body.clone(), split, etag("v1"))]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::Io(_))
    ));
    server.finish();
    let sidecar = directory.metadata_path();
    let raw = std::fs::read_to_string(&sidecar)
        .unwrap()
        .replace(&request.url, "http://127.0.0.1:9/changed");
    std::fs::write(sidecar, raw).unwrap();
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::SourceChanged)
    );
    assert_eq!(std::fs::read(directory.part_path()).unwrap(), body[..split]);
}

#[test]
fn wrong_size_and_hash_never_activate() {
    let body = b"size and hash".to_vec();
    let server = spawn_server(vec![reply(200, body.clone(), body.len(), Vec::new())]);
    let directory = TempDir::new();
    let mut request = directory.request(server.url.clone(), &body);
    request.expected_size += 1;
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::SizeMismatch)
    );
    assert!(!directory.final_path().exists());
    server.finish();

    let server = spawn_server(vec![reply(200, body.clone(), body.len(), Vec::new())]);
    let directory = TempDir::new();
    let mut request = directory.request(server.url.clone(), &body);
    request.expected_sha256 = hash(b"different");
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::HashMismatch)
    );
    assert!(!directory.final_path().exists());
    assert!(directory.part_path().exists());
    server.finish();
}

#[test]
fn cancellation_preserves_only_staging() {
    let body = vec![7u8; 4096];
    let (sent_tx, sent_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let response_body = body.clone();
    let handler: Handler = Box::new(move |mut stream, _| {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n",
            response_body.len()
        )
        .unwrap();
        stream.write_all(&response_body[..32]).unwrap();
        stream.flush().unwrap();
        sent_tx.send(()).unwrap();
        release_rx.recv().unwrap();
        let _ = stream.write_all(&response_body[32..]);
        let _ = stream.flush();
        close_gracefully(stream);
    });
    let server = spawn_server(vec![handler]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let worker = std::thread::spawn(move || manager().download(&request, &worker_cancel));
    sent_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::fs::metadata(directory.part_path())
        .map(|metadata| metadata.len())
        .unwrap_or(0)
        < 32
    {
        assert!(
            Instant::now() < deadline,
            "client did not write the first chunk"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    cancel.store(true, Ordering::Release);
    release_tx.send(()).unwrap();
    assert_eq!(worker.join().unwrap(), Err(DownloadError::Cancelled));
    assert!(!directory.final_path().exists());
    assert!(directory.part_path().exists());
    assert!(std::fs::metadata(directory.part_path()).unwrap().len() < body.len() as u64);
    server.finish();
}

#[test]
fn precancel_and_invalid_sources_have_no_side_effects() {
    let directory = TempDir::new();
    let body = b"precancel".to_vec();
    let request = directory.request("http://127.0.0.1:9/model.gguf".into(), &body);
    assert_eq!(
        manager().download(&request, &AtomicBool::new(true)),
        Err(DownloadError::Cancelled)
    );
    assert!(!directory.part_path().exists());
    assert!(!directory.metadata_path().exists());

    for url in [
        "http://example.com/model.gguf",
        "file:///tmp/model.gguf",
        "https://user:secret@example.com/model.gguf",
    ] {
        let mut request = directory.request(url.into(), &body);
        request.directory = PathBuf::from("relative");
        assert!(matches!(
            manager().download(&request, &AtomicBool::new(false)),
            Err(DownloadError::InvalidSource | DownloadError::InvalidDestination)
        ));
    }
    let mut request = directory.request("http://example.com/model.gguf".into(), &body);
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::InvalidSource)
    );
    request.url = "http://127.0.0.1:9/model.gguf".into();
    request.expected_size = 0;
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::InvalidSource)
    );
}

#[test]
fn redirects_are_not_followed() {
    let body = b"redirect".to_vec();
    let server = spawn_server(vec![reply(
        302,
        Vec::new(),
        0,
        vec![("Location", "http://127.0.0.1:9/other".into())],
    )]);
    let directory = TempDir::new();
    let request = directory.request(server.url.clone(), &body);
    assert!(matches!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::InvalidResponse(_))
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    assert!(!directory.final_path().exists());
    server.finish();
}

#[cfg(unix)]
#[test]
fn symlink_staging_is_rejected_without_touching_target() {
    let directory = TempDir::new();
    let body = b"symlink".to_vec();
    let target = directory.0.join("target");
    std::fs::write(&target, b"unchanged").unwrap();
    std::os::unix::fs::symlink(&target, directory.part_path()).unwrap();
    let request = directory.request("http://127.0.0.1:9/model.gguf".into(), &body);
    assert_eq!(
        manager().download(&request, &AtomicBool::new(false)),
        Err(DownloadError::InvalidStaging)
    );
    assert_eq!(std::fs::read(target).unwrap(), b"unchanged");
}

#[test]
fn explicit_discard_clears_only_owned_staging() {
    let directory = TempDir::new();
    let body = b"discard".to_vec();
    std::fs::write(directory.part_path(), &body).unwrap();
    std::fs::write(directory.metadata_path(), b"{}").unwrap();
    std::fs::write(directory.final_path(), b"published").unwrap();
    let unrelated = directory.0.join("keep.txt");
    std::fs::write(&unrelated, b"keep").unwrap();
    let request = directory.request("http://127.0.0.1:9/model.gguf".into(), &body);
    manager().discard_staging(&request).unwrap();
    assert!(!directory.part_path().exists());
    assert!(!directory.metadata_path().exists());
    assert_eq!(std::fs::read(directory.final_path()).unwrap(), b"published");
    assert_eq!(std::fs::read(unrelated).unwrap(), b"keep");
}
