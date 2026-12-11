mod state;

use serde_json::json;
use state::{ActionError, ActionRequest, AppState};
use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

const SCHEMA_JSON: &str = include_str!("../schema/state_action.schema.json");

struct Hub {
    state: AppState,
    subscribers: Vec<mpsc::Sender<String>>,
}

impl Hub {
    fn new() -> Self {
        Self {
            state: AppState::new(),
            subscribers: Vec::new(),
        }
    }

    fn broadcast(&mut self, seq: u64, payload: &str) {
        let frame = format!("id: {seq}\nevent: state\ndata: {payload}\n\n");
        self.subscribers.retain(|tx| tx.send(frame.clone()).is_ok());
    }
}

fn write_http(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, hub: Arc<Mutex<Hub>>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        write_http(&mut stream, "400 Bad Request", "application/json", r#"{"error":"bad request"}"#);
        return;
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or("/");

    let mut content_len: usize = 0;
    loop {
        let mut hline = String::new();
        if reader.read_line(&mut hline).unwrap_or(0) == 0 || hline == "\r\n" || hline == "\n" {
            break;
        }
        if let Some((k, v)) = hline.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }

    if content_len > 1_048_576 {
        write_http(&mut stream, "413 Payload Too Large", "application/json", r#"{"error":"payload too large"}"#);
        return;
    }

    let mut body_buf = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body_buf).is_err() {
        write_http(&mut stream, "400 Bad Request", "application/json", r#"{"error":"incomplete body"}"#);
        return;
    }

    match (method, path) {
        ("GET", "/health") => {
            let guard = hub.lock().unwrap_or_else(|e| e.into_inner());
            let out = json!({"status": "ok", "seq": guard.state.seq, "mode": guard.state.mode}).to_string();
            write_http(&mut stream, "200 OK", "application/json", &out);
        }
        ("GET", "/schema") => {
            write_http(&mut stream, "200 OK", "application/schema+json", SCHEMA_JSON);
        }
        ("GET", "/state") => {
            let guard = hub.lock().unwrap_or_else(|e| e.into_inner());
            let out = serde_json::to_string(&guard.state).unwrap_or_default();
            write_http(&mut stream, "200 OK", "application/json", &out);
        }
        ("POST", "/action") => {
            let req: ActionRequest = match serde_json::from_slice(&body_buf) {
                Ok(v) => v,
                Err(e) => {
                    let out = json!({"error": format!("Invalid action JSON: {e}")}).to_string();
                    write_http(&mut stream, "400 Bad Request", "application/json", &out);
                    return;
                }
            };
            let mut guard = hub.lock().unwrap_or_else(|e| e.into_inner());
            match guard.state.apply(req) {
                Ok(snapshot) => {
                    let seq = guard.state.seq;
                    let out = snapshot.to_string();
                    guard.broadcast(seq, &out);
                    drop(guard);
                    write_http(&mut stream, "200 OK", "application/json", &out);
                }
                Err(ActionError::BadRequest(msg)) => {
                    let out = json!({"error": msg}).to_string();
                    write_http(&mut stream, "400 Bad Request", "application/json", &out);
                }
                Err(ActionError::Conflict(msg)) => {
                    let out = json!({"error": msg}).to_string();
                    write_http(&mut stream, "409 Conflict", "application/json", &out);
                }
            }
        }
        ("GET", "/events") => {
            let (tx, rx) = mpsc::channel::<String>();
            let (seq, initial) = {
                let mut guard = hub.lock().unwrap_or_else(|e| e.into_inner());
                guard.subscribers.push(tx);
                (guard.state.seq, serde_json::to_string(&guard.state).unwrap_or_default())
            };
            let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nAccess-Control-Allow-Origin: *\r\n\r\n";
            if stream.write_all(headers.as_bytes()).is_err() {
                return;
            }
            if stream.write_all(format!("id: {seq}\nevent: state\ndata: {initial}\n\n").as_bytes()).is_err() {
                return;
            }
            let _ = stream.flush();
            while let Ok(frame) = rx.recv() {
                if stream.write_all(frame.as_bytes()).is_err() {
                    break;
                }
                let _ = stream.flush();
            }
        }
        ("GET", "/") => {
            let html = r#"<!doctype html><html><body style="font-family:system-ui;background:#0b1220;color:#e2e8f0;padding:24px">
<h2>caselock — live state observer (SSE /events)</h2>
<pre id="out" style="background:#111b33;padding:16px;border-radius:10px"></pre>
<script>
const es = new EventSource('/events');
es.addEventListener('state', e => { document.getElementById('out').textContent = JSON.stringify(JSON.parse(e.data), null, 2); });
</script></body></html>"#;
            write_http(&mut stream, "200 OK", "text/html; charset=utf-8", html);
        }
        _ => {
            write_http(&mut stream, "404 Not Found", "application/json", r#"{"error":"not found"}"#);
        }
    }
}

fn main() {
    let addr = env::var("CASELOCK_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
        eprintln!("Failed to bind {addr}: {e}");
        std::process::exit(1);
    });
    eprintln!("caselock listening on http://{addr}");
    let hub = Arc::new(Mutex::new(Hub::new()));
    for conn in listener.incoming().flatten() {
        let h = Arc::clone(&hub);
        thread::spawn(move || handle_client(conn, h));
    }
}
