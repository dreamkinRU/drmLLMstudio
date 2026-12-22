//! Loopback monitor channel (M2) — docs/engineering/LOOPBACK_MONITOR_DESIGN.md (APPROVED 2026-12-22).
//! Read state + stop/cancel only. Authenticated on every /api route, Host/Origin
//! allowlist against DNS rebinding, no CORS headers. Std-only HTTP, no new dependencies.
//! Full monitor UI lands in M3; this module provides the channel and a bootstrap page.

use crate::host::Host;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const DEFAULT_PORT: u16 = 47823;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_CONCURRENT: u64 = 8;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct MonitorHandle {
    addr: String,
    shutdown: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MonitorHandle {
    pub(crate) fn addr(&self) -> &str {
        &self.addr
    }

    pub(crate) fn shutdown(mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(&self.addr);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for MonitorHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(&self.addr);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn generate_token() -> String {
    use std::hash::{BuildHasher, Hash, Hasher};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut token = String::with_capacity(32);
    for salt in 0u64..2 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        (nanos, std::process::id(), salt).hash(&mut hasher);
        token.push_str(&format!("{:016x}", hasher.finish()));
    }
    token
}

pub(crate) fn start(host: Host) -> Result<MonitorHandle, String> {
    let token = generate_token();
    // G-MON-01: loopback bind only; ephemeral fallback if the default port is busy.
    let listener = match TcpListener::bind(("127.0.0.1", DEFAULT_PORT)) {
        Ok(listener) => listener,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("monitor bind: {e}"))?,
    };
    let addr = listener
        .local_addr()
        .map_err(|e| format!("monitor addr: {e}"))?
        .to_string();
    let shutdown = Arc::new(AtomicBool::new(false));
    let active = Arc::new(AtomicU64::new(0));
    let flag = Arc::clone(&shutdown);
    let active_clone = Arc::clone(&active);
    let thread = std::thread::Builder::new()
        .name("drm-monitor".into())
        .spawn(move || accept_loop(listener, host, token, flag, active_clone))
        .map_err(|e| format!("monitor thread: {e}"))?;
    Ok(MonitorHandle {
        addr,
        shutdown,
        thread: Some(thread),
    })
}

fn accept_loop(
    listener: TcpListener,
    host: Host,
    token: String,
    shutdown: Arc<AtomicBool>,
    active: Arc<AtomicU64>,
) {
    for stream in listener.incoming() {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        if active.load(Ordering::SeqCst) >= MAX_CONCURRENT {
            let _ = write_simple(stream, 503, "application/json", br#"{"error":"busy"}"#);
            continue;
        }
        active.fetch_add(1, Ordering::SeqCst);
        let host = host.clone();
        let token = token.clone();
        let active_conn = Arc::clone(&active);
        let spawned = std::thread::Builder::new()
            .name("drm-monitor-conn".into())
            .spawn(move || {
                let _ = handle_conn(stream, &host, &token);
                active_conn.fetch_sub(1, Ordering::SeqCst);
            });
        if spawned.is_err() {
            active.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn read_request(stream: &mut TcpStream) -> Result<Request, u16> {
    stream.set_read_timeout(Some(IO_TIMEOUT)).ok();
    stream.set_write_timeout(Some(IO_TIMEOUT)).ok();
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).map_err(|_| 408u16)?;
        if n == 0 {
            return Err(400);
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > MAX_HEADER_BYTES {
            return Err(431);
        }
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let head = std::str::from_utf8(&buf[..header_end]).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let request_line = lines.next().ok_or(400u16)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or(400u16)?.to_ascii_uppercase();
    let target = parts.next().ok_or(400u16)?;
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };
    let mut headers = Vec::new();
    let mut content_length = 0usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').ok_or(400u16)?;
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name == "content-length" {
            content_length = value.parse::<usize>().map_err(|_| 400u16)?;
            if content_length > MAX_BODY_BYTES {
                return Err(413);
            }
        }
        headers.push((name, value));
    }
    let mut body = buf[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).map_err(|_| 408u16)?;
        if n == 0 {
            return Err(400);
        }
        body.extend_from_slice(&chunk[..n]);
        if body.len() > MAX_BODY_BYTES {
            return Err(413);
        }
    }
    body.truncate(content_length);
    Ok(Request {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

fn host_allowed(req: &Request, port: u16) -> bool {
    let ok_host = |value: &str| {
        value == "127.0.0.1"
            || value == "localhost"
            || value == format!("127.0.0.1:{port}")
            || value == format!("localhost:{port}")
    };
    match header(req, "host") {
        Some(host) if ok_host(host) => {}
        _ => return false,
    }
    if let Some(origin) = header(req, "origin") {
        let ok = origin == format!("http://127.0.0.1:{port}")
            || origin == format!("http://localhost:{port}");
        if !ok {
            return false;
        }
    }
    true
}

fn token_eq(provided: &str, expected: &str) -> bool {
    let (a, b) = (provided.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(v)
        } else {
            None
        }
    })
}

#[derive(serde::Deserialize)]
struct CancelBody {
    session_id: String,
    generation_id: String,
    stream_epoch: String,
    operation_id: String,
}

fn json_response(status: u16, value: serde_json::Value) -> Response {
    Response {
        status,
        content_type: "application/json",
        body: serde_json::to_vec(&value).unwrap_or_else(|_| b"{\"error\":\"serialize\"}".to_vec()),
    }
}

fn json_value<T: serde::Serialize>(status: u16, value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => Response {
            status,
            content_type: "application/json",
            body,
        },
        Err(_) => json_response(500, serde_json::json!({"error": "serialize"})),
    }
}

fn route(req: &Request, host: &Host, token: &str) -> Response {
    if req.method == "GET" && req.path == "/" {
        // Bootstrap page distributes the token same-origin (design section 6);
        // every /api route below is token-gated (G-MON-02).
        let page = PAGE.replace("__TOKEN__", token);
        return Response {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: page.into_bytes(),
        };
    }
    if !req.path.starts_with("/api/") {
        return json_response(404, serde_json::json!({"error": "not found"}));
    }
    let provided = header(req, "x-monitor-token").unwrap_or("");
    if !token_eq(provided, token) {
        return json_response(401, serde_json::json!({"error": "unauthorized"}));
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/status") => match host.status() {
            Ok(value) => json_value(200, &value),
            Err(e) => json_response(500, serde_json::json!({"error": e})),
        },
        ("GET", "/api/hardware") => match host.hardware() {
            Ok(value) => json_value(200, &value),
            Err(e) => json_response(500, serde_json::json!({"error": e})),
        },
        ("GET", "/api/sessions") => match host.sessions() {
            Ok(value) => json_value(200, &value),
            Err(e) => json_response(500, serde_json::json!({"error": e})),
        },
        ("GET", "/api/history") => {
            let session = query_param(&req.query, "session").unwrap_or_default().to_string();
            let limit = query_param(&req.query, "limit")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(50);
            let after = query_param(&req.query, "after").map(str::to_owned);
            match host.history(session, limit, after) {
                Ok(value) => json_value(200, &value),
                Err(e) => json_response(403, serde_json::json!({"error": e})),
            }
        }
        ("POST", "/api/cancel") => {
            // G-MON-04: cancel only through the existing policy-gated Host path.
            match serde_json::from_slice::<CancelBody>(&req.body) {
                Ok(body) => match host.cancel_generation(
                    body.session_id,
                    body.generation_id,
                    body.stream_epoch,
                    body.operation_id,
                ) {
                    Ok(value) => json_value(200, &value),
                    Err(e) => json_response(403, serde_json::json!({"error": e})),
                },
                Err(_) => json_response(400, serde_json::json!({"error": "bad cancel body"})),
            }
        }
        (_, "/api/status") | (_, "/api/hardware") | (_, "/api/sessions") | (_, "/api/history")
        | (_, "/api/cancel") => json_response(405, serde_json::json!({"error": "method"})),
        _ => json_response(404, serde_json::json!({"error": "not found"})),
    }
}

fn handle_conn(mut stream: TcpStream, host: &Host, token: &str) {
    let port = stream
        .local_addr()
        .map(|a| a.port())
        .unwrap_or(DEFAULT_PORT);
    let req = match read_request(&mut stream) {
        Ok(req) => req,
        Err(code) => {
            let _ = write_simple(stream, code, "application/json", br#"{"error":"bad request"}"#);
            return;
        }
    };
    // G-MON-06: Host/Origin allowlist against DNS rebinding.
    if !host_allowed(&req, port) {
        let _ = write_simple(
            stream,
            403,
            "application/json",
            br#"{"error":"forbidden origin"}"#,
        );
        return;
    }
    let response = route(&req, host, token);
    let _ = write_response(&mut stream, response);
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        431 => "Headers Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn write_response(stream: &mut TcpStream, res: Response) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        res.status,
        status_text(res.status),
        res.content_type,
        res.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&res.body)
}

fn write_simple(
    mut stream: TcpStream,
    status: u16,
    content_type: &'static str,
    body: &[u8],
) -> std::io::Result<()> {
    write_response(
        &mut stream,
        Response {
            status,
            content_type,
            body: body.to_vec(),
        },
    )
}

const PAGE: &str = r#"<!doctype html>
<html lang="ru"><head><meta charset="utf-8"><title>drmLLMstudio Monitor</title></head>
<body>
<h1>drmLLMstudio Monitor</h1>
<p>Loopback monitor, M2 bootstrap (full UI lands in M3). API: <code>/api/status</code>,
<code>/api/hardware</code>, <code>/api/sessions</code>, <code>/api/history?session=…</code>,
POST <code>/api/cancel</code>. All API calls require the embedded token header.</p>
<pre id="out">loading…</pre>
<script>
const TOKEN = "__TOKEN__";
async function api(path, opts) {
  const r = await fetch(location.origin + path, Object.assign({}, opts, {
    headers: Object.assign({"X-Monitor-Token": TOKEN}, (opts && opts.headers) || {})
  }));
  return r.json();
}
async function refresh() {
  const out = document.getElementById("out");
  try {
    const status = await api("/api/status");
    const sessions = await api("/api/sessions");
    out.textContent = JSON.stringify({status, sessions}, null, 2);
  } catch (e) { out.textContent = String(e); }
}
refresh();
setInterval(refresh, 2000);
</script>
</body></html>"#;
