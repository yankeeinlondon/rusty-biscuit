//! A daemon that answers whatever a test tells it to, over the real local
//! connection.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use observed_mqtt::ipc::{Endpoint, read_frame, write_frame};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt as _;
use tokio::task::JoinHandle;

pub enum Reply {
    /// A successful result.
    Data(Value),
    /// A registered error code, and whether it is retryable.
    Refuse(&'static str, bool),
    /// The whole envelope, which gets the request's ID.
    Envelope(Value),
    /// Never answer, and leave the connection open.
    Silence,
    /// Close the connection instead of answering.
    HangUp,
}

pub struct Fake {
    pub dir: Arc<TempDir>,
    /// Which configuration it claims to use.
    pub binding: Arc<Mutex<String>>,
    asked: Arc<Mutex<Vec<Value>>>,
    server: JoinHandle<()>,
}

impl Fake {
    pub async fn new(answer: impl FnMut(&Value) -> Reply + Send + 'static) -> Self {
        Self::at(Arc::new(tempfile::tempdir().unwrap()), answer).await
    }

    /// Serve in the directory of a daemon that may only just have stopped.
    pub async fn at(dir: Arc<TempDir>, mut answer: impl FnMut(&Value) -> Reply + Send + 'static) -> Self {
        let endpoint = Endpoint::new(&dir.path().join("run")).unwrap();
        let started = Instant::now();
        let claim = loop {
            match endpoint.claim() {
                Ok(claim) => break claim,
                Err(error) => assert!(started.elapsed() < Duration::from_secs(20), "{error}"),
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        };
        let mut listener = claim.listen().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        let binding = Arc::new(Mutex::new("ab".repeat(32)));
        let claimed = binding.clone();
        let server = tokio::spawn(async move {
            let _claim = claim;
            let mut silent = Vec::new();
            loop {
                let mut stream = listener.accept().await.unwrap();
                let Ok(body) = read_frame(&mut stream).await else { continue };
                let request: Value = serde_json::from_slice(&body).unwrap();
                // Every change starts with this question. It is not the test's business.
                let is_preflight = request["op"] == "config_identity";
                let reply = if is_preflight {
                    Reply::Data(json!({ "binding": *claimed.lock().unwrap() }))
                } else {
                    answer(&request)
                };
                let mut envelope = match reply {
                    Reply::Data(data) => json!({ "version": 2, "ok": true, "data": data }),
                    Reply::Refuse(code, retryable) => json!({
                        "version": 2, "ok": false,
                        "error": { "code": code, "message": "scripted", "retryable": retryable },
                    }),
                    Reply::Envelope(envelope) => envelope,
                    Reply::HangUp => {
                        log.lock().unwrap().push(request);
                        continue;
                    }
                    Reply::Silence => {
                        silent.push(stream);
                        log.lock().unwrap().push(request);
                        continue;
                    }
                };
                envelope["request_id"] = request["request_id"].clone();
                if !is_preflight {
                    log.lock().unwrap().push(request);
                }
                write_frame(&mut stream, &serde_json::to_vec(&envelope).unwrap()).await.unwrap();
                let _ = stream.shutdown().await;
                let _ = tokio::io::copy(&mut stream, &mut tokio::io::sink()).await;
            }
        });
        Self { dir, binding, asked, server }
    }

    pub fn runtime_dir(&self) -> PathBuf {
        self.dir.path().join("run")
    }

    /// An empty directory for the command's own files.
    pub fn files(&self) -> PathBuf {
        let files = self.dir.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        files
    }

    pub fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }

    pub async fn until_asked(&self, count: usize) {
        let started = Instant::now();
        while self.asked().len() < count {
            assert!(started.elapsed() < Duration::from_secs(20), "asked only {:?}", self.asked());
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.server.abort();
    }
}
