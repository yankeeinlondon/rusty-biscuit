//! A loopback S3 endpoint for the R2 adapter's wire tests.
//!
//! One background thread serves minimal HTTP/1.1 on `127.0.0.1:0`, one
//! request per connection (`Connection: close`, so a pooled connection never
//! turns into a spurious transport retry). Every request is recorded with its
//! method, raw path, query, lowercased headers, and body. Replies are
//! scripted in order; once the script is empty the fallback reply (500
//! unless set) answers. A [`Reply::silent`] holds the connection open without
//! answering, so a client timeout is exercised without the test sleeping; a
//! [`Reply::hang_up`] closes it unanswered.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// One request as it arrived.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub method: String,
    /// The path exactly as sent, percent-encoding included.
    pub path: String,
    pub query: String,
    /// Names lowercased, in arrival order.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    silent: bool,
    hang_up: bool,
}

const LAST_MODIFIED: &str = "Sun, 15 Nov 2026 00:00:00 GMT";

impl Reply {
    pub fn status(status: u16) -> Self {
        Self { status, headers: Vec::new(), body: Vec::new(), silent: false, hang_up: false }
    }

    /// An S3 error document.
    pub fn error(status: u16, code: &str) -> Self {
        let body = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code><Message>{code}</Message></Error>");
        Self::status(status).header("Content-Type", "application/xml").body(body)
    }

    /// A GET of an object.
    pub fn object(etag: &str, body: impl Into<Vec<u8>>) -> Self {
        Self::status(200).header("ETag", etag).header("Last-Modified", LAST_MODIFIED).body(body)
    }

    /// A HEAD of an object of `size` bytes (no body is sent).
    pub fn head(etag: &str, size: u64) -> Self {
        Self::status(200)
            .header("ETag", etag)
            .header("Last-Modified", LAST_MODIFIED)
            .header("Content-Length", &size.to_string())
    }

    /// A successful PUT.
    pub fn put(etag: &str) -> Self {
        Self::status(200).header("ETag", etag)
    }

    /// Holds the connection open and never answers.
    pub fn silent() -> Self {
        Self { silent: true, ..Self::status(0) }
    }

    /// Reads the request, then closes the connection without answering: a
    /// response lost after the request arrived.
    pub fn hang_up() -> Self {
        Self { hang_up: true, ..Self::status(0) }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }
}

/// A ListObjectsV2 page of `(key, etag, size)`; `truncated` and `next` are
/// written as given, so an inconsistent page can be served on purpose.
pub fn list_page(objects: &[(&str, &str, u64)], truncated: bool, next: Option<&str>) -> Reply {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>evidence</Name>",
    );
    xml.push_str(&format!("<KeyCount>{}</KeyCount><IsTruncated>{truncated}</IsTruncated>", objects.len()));
    for (key, etag, size) in objects {
        let etag = etag.replace('"', "&quot;");
        xml.push_str(&format!(
            "<Contents><Key>{key}</Key><LastModified>2026-11-15T00:00:00.000Z</LastModified><ETag>{etag}</ETag><Size>{size}</Size></Contents>"
        ));
    }
    if let Some(next) = next {
        xml.push_str(&format!("<NextContinuationToken>{next}</NextContinuationToken>"));
    }
    xml.push_str("</ListBucketResult>");
    Reply::status(200).header("Content-Type", "application/xml").body(xml)
}

#[derive(Default)]
struct State {
    script: VecDeque<Reply>,
    fallback: Option<Reply>,
    requests: Vec<Recorded>,
    held: Vec<TcpStream>,
}

pub struct S3Fake {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl S3Fake {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let address = listener.local_addr().expect("address");
        let state = Arc::new(Mutex::new(State::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let state = state.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    serve(stream, &state);
                }
            })
        };
        Self { address, state, stop, thread: Some(thread) }
    }

    /// `http://127.0.0.1:<port>`.
    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Queue replies, answered in order.
    pub fn reply(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().expect("lock").script.extend(replies);
    }

    /// The reply once the script is exhausted.
    pub fn fallback(&self, reply: Reply) {
        self.state.lock().expect("lock").fallback = Some(reply);
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.state.lock().expect("lock").requests.clone()
    }
}

impl Drop for S3Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read_request(stream: &TcpStream) -> Option<Recorded> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (target, String::new()),
    };
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    let find = |name: &str| headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone());
    let mut body = Vec::new();
    if find("transfer-encoding").is_some_and(|value| value.eq_ignore_ascii_case("chunked")) {
        loop {
            let mut size = String::new();
            reader.read_line(&mut size).ok()?;
            let size = usize::from_str_radix(size.trim().split(';').next()?, 16).ok()?;
            let mut chunk = vec![0; size + 2];
            reader.read_exact(&mut chunk).ok()?;
            if size == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..size]);
        }
    } else if let Some(length) = find("content-length").and_then(|value| value.parse::<usize>().ok()) {
        body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
    }
    Some(Recorded { method, path, query, headers, body })
}

fn serve(mut stream: TcpStream, state: &Mutex<State>) {
    let Some(request) = read_request(&stream) else { return };
    let is_head = request.method == "HEAD";
    let reply = {
        let mut state = state.lock().expect("lock");
        state.requests.push(request);
        let fallback = state.fallback.clone();
        state.script.pop_front().or(fallback).unwrap_or_else(|| Reply::error(500, "Unscripted"))
    };
    if reply.silent {
        state.lock().expect("lock").held.push(stream);
        return;
    }
    if reply.hang_up {
        let _ = stream.shutdown(std::net::Shutdown::Both);
        return;
    }
    let mut head = format!("HTTP/1.1 {} Fake\r\nConnection: close\r\n", reply.status);
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if !reply.headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
        head.push_str(&format!("Content-Length: {}\r\n", reply.body.len()));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    if !is_head {
        let _ = stream.write_all(&reply.body);
    }
    let _ = stream.flush();
}
