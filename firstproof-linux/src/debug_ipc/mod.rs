pub mod handlers;
mod params;

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub use handlers::{handle_ipc_command, state_snapshot_json, IpcCommandOutcome};

const DEFAULT_SOCKET_PATH: &str = "/tmp/firstproof-debug.sock";
const MAX_REQUEST_BYTES: usize = 65_536;

/// Incoming JSON command parsed from a Unix domain socket client.
pub struct IpcRequest {
    pub payload: Result<serde_json::Value, String>,
    pub reply: SyncSender<String>,
}

/// Filters `--enable-debug-ipc` from process args before handing remaining args to `GApplication`,
/// returning `(filtered_args, should_enable_debug_ipc)`.
pub fn parse_cli_args() -> (Vec<String>, bool) {
    let mut cli_flag = false;
    let filtered = std::env::args()
        .filter(|arg| {
            if arg == "--enable-debug-ipc" {
                cli_flag = true;
                false
            } else {
                true
            }
        })
        .collect();
    (filtered, should_enable_debug_ipc(cli_flag))
}

/// Returns true when the Debug IPC socket server should start:
/// always in debug builds, or in release builds with `--enable-debug-ipc` / `FIRSTPROOF_DEBUG_IPC`.
pub fn should_enable_debug_ipc(cli_flag: bool) -> bool {
    if cfg!(debug_assertions) || cli_flag {
        return true;
    }
    matches!(
        std::env::var("FIRSTPROOF_DEBUG_IPC").ok().as_deref(),
        Some(v) if !v.trim().is_empty() && v.trim() != "0"
    )
}

/// Resolves the Debug IPC Unix domain socket path (`FIRSTPROOF_SOCKET` or `/tmp/firstproof-debug.sock`).
pub fn resolve_socket_path() -> PathBuf {
    std::env::var("FIRSTPROOF_SOCKET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_SOCKET_PATH))
}

/// Non-blocking Unix domain socket listener forwarding requests to the GTK main loop.
/// Stops the listener thread and unlinks the socket file cleanly on `Drop`.
pub struct DebugIpcServer {
    socket_path: PathBuf,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DebugIpcServer {
    pub fn socket_path(&self) -> &std::path::Path {
        &self.socket_path
    }
}

impl Drop for DebugIpcServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

/// Binds a Debug IPC server at `socket_path` with `0o600` permissions and returns a channel
/// receiving client requests to be dispatched on the UI / state-owning thread.
pub fn start_server_at(socket_path: PathBuf) -> std::io::Result<(DebugIpcServer, Receiver<IpcRequest>)> {
    match std::fs::remove_file(&socket_path) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    let listener = UnixListener::bind(&socket_path)?;
    listener.set_nonblocking(true)?;
    let meta = std::fs::metadata(&socket_path)?;
    let mut perms = meta.permissions();
    perms.set_mode(0o600);
    if let Err(err) = std::fs::set_permissions(&socket_path, perms) {
        drop(listener);
        let _ = std::fs::remove_file(&socket_path);
        return Err(err);
    }

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    let (tx, rx) = mpsc::channel::<IpcRequest>();

    let handle = thread::spawn(move || {
        while !stop_bg.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let tx_c = tx.clone();
                    thread::spawn(move || handle_client(stream, tx_c));
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(err) => {
                    if !stop_bg.load(Ordering::Relaxed) {
                        eprintln!("firstproof-linux: Debug IPC accept error: {err}");
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        }
    });

    Ok((
        DebugIpcServer {
            socket_path,
            stop,
            handle: Some(handle),
        },
        rx,
    ))
}

fn handle_client(mut stream: UnixStream, tx: mpsc::Sender<IpcRequest>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let mut oversized = false;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if let Some(pos) = chunk[..n].iter().position(|&b| b == b'\n') {
                    buf.extend_from_slice(&chunk[..pos]);
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > MAX_REQUEST_BYTES {
                    oversized = true;
                    break;
                }
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(_) => return,
        }
    }
    if buf.is_empty() {
        return;
    }
    if oversized {
        let _ = stream.write_all(b"{\"status\":\"error\",\"message\":\"Request exceeds 64 KiB limit\"}\n");
        let _ = stream.flush();
        return;
    }

    let payload = serde_json::from_slice::<serde_json::Value>(&buf)
        .map_err(|e| format!("Invalid JSON: {e}"));
    let (reply_tx, reply_rx) = mpsc::sync_channel::<String>(1);
    if tx.send(IpcRequest { payload, reply: reply_tx }).is_err() {
        let _ = stream.write_all(b"{\"status\":\"error\",\"message\":\"IPC server shutting down\"}\n");
        return;
    }
    let mut response = reply_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| "{\"status\":\"error\",\"message\":\"IPC dispatch timed out\"}\n".to_string());
    if !response.ends_with('\n') {
        response.push('\n');
    }
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}
