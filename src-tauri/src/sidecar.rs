use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io,
    path::Path,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
    sync::oneshot,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RELEASE_EXE: &str = "polestar-sidecar.exe";

type Reply = Result<Value, String>;

/// One line from the sidecar: the answer to a request, or an unprompted event.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    Response { id: u64, result: Reply },
    Event { name: String, data: Value },
}

/// Parses one JSON line written by the sidecar.
///
/// # Errors
/// Fails on lines that are neither a response nor an event.
pub fn parse_line(line: &str) -> Result<Incoming, String> {
    let v: Value =
        serde_json::from_str(line).map_err(|e| format!("bad JSON from sidecar ({e}): {line}"))?;
    if let Some(id) = v["id"].as_u64() {
        let result = if v["ok"] == Value::Bool(true) {
            Ok(v["data"].clone())
        } else {
            Err(v["error"].as_str().unwrap_or("Unknown error").to_string())
        };
        return Ok(Incoming::Response { id, result });
    }
    if let Some(name) = v["event"].as_str() {
        return Ok(Incoming::Event {
            name: name.to_string(),
            data: v["data"].clone(),
        });
    }
    Err(format!("unexpected line from sidecar: {line}"))
}

/// The command that starts the Python car service: the project venv in debug builds,
/// the bundled executable next to the app in release builds.
///
/// # Errors
/// Fails when the interpreter or executable isn't where it should be.
pub fn launch_command() -> Result<Command, String> {
    let mut cmd = if cfg!(debug_assertions) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .ok_or("no project root")?;
        let python = root.join(".venv").join("Scripts").join("python.exe");
        if !python.exists() {
            return Err(format!("Python venv not found at {}", python.display()));
        }
        let mut c = Command::new(python);
        c.args(["-m", "polestar_sidecar"])
            .current_dir(root.join("sidecar"));
        c
    } else {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let sidecar = exe.with_file_name(RELEASE_EXE);
        if !sidecar.exists() {
            return Err(format!("Car service not found at {}", sidecar.display()));
        }
        Command::new(sidecar)
    };
    cmd.creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

/// A running sidecar process, spoken to with JSON lines over stdin/stdout.
pub struct Sidecar {
    stdin: tokio::sync::Mutex<ChildStdin>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Reply>>>,
    next_id: AtomicU64,
}

impl Sidecar {
    /// Starts the process; `on_event` receives every event, plus `sidecar_exited` if it dies.
    ///
    /// # Errors
    /// Fails when the process can't be started.
    pub fn spawn(
        mut cmd: Command,
        on_event: impl Fn(&str, Value) + Send + 'static,
    ) -> io::Result<Arc<Self>> {
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| io::Error::other("no stderr"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("no stdin"))?;
        let me = Arc::new(Self {
            stdin: tokio::sync::Mutex::new(stdin),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        });

        let reader = me.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                match parse_line(&line) {
                    Ok(Incoming::Response { id, result }) => {
                        let waiter = reader.pending.lock().expect("pending lock").remove(&id);
                        match waiter {
                            Some(tx) => {
                                let _ = tx.send(result);
                            }
                            None => eprintln!("Sidecar answered unknown request {id}"),
                        }
                    }
                    Ok(Incoming::Event { name, data }) => on_event(&name, data),
                    Err(e) => eprintln!("{e}"),
                }
            }
            let waiting: Vec<_> = reader
                .pending
                .lock()
                .expect("pending lock")
                .drain()
                .collect();
            for (_, tx) in waiting {
                let _ = tx.send(Err("The car service stopped".into()));
            }
            let status = child
                .wait()
                .await
                .map(|s| s.to_string())
                .unwrap_or_else(|e| e.to_string());
            eprintln!("Sidecar exited: {status}");
            on_event("sidecar_exited", json!({ "status": status }));
        });

        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                eprintln!("[sidecar] {line}");
            }
        });
        Ok(me)
    }

    /// Sends one command and waits for its answer.
    ///
    /// # Errors
    /// Returns the sidecar's error message, or why the request couldn't be delivered.
    pub async fn request(&self, cmd: &str, args: Value) -> Reply {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().expect("pending lock").insert(id, tx);
        let line = json!({ "id": id, "cmd": cmd, "args": args }).to_string() + "\n";
        let written = {
            let mut stdin = self.stdin.lock().await;
            match stdin.write_all(line.as_bytes()).await {
                Ok(()) => stdin.flush().await,
                Err(e) => Err(e),
            }
        };
        if let Err(e) = written {
            self.pending.lock().expect("pending lock").remove(&id);
            return Err(format!("The car service isn't running ({e})"));
        }
        rx.await
            .map_err(|_| "The car service stopped".to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_response() {
        assert_eq!(
            parse_line(r#"{"id": 3, "ok": true, "data": {"soc": 90}}"#).unwrap(),
            Incoming::Response {
                id: 3,
                result: Ok(json!({"soc": 90}))
            }
        );
    }

    #[test]
    fn error_response() {
        assert_eq!(
            parse_line(r#"{"id": 4, "ok": false, "error": "The car is offline"}"#).unwrap(),
            Incoming::Response {
                id: 4,
                result: Err("The car is offline".into())
            }
        );
    }

    #[test]
    fn event() {
        assert_eq!(
            parse_line(r#"{"event": "battery", "data": {"soc": 41}}"#).unwrap(),
            Incoming::Event {
                name: "battery".into(),
                data: json!({"soc": 41})
            }
        );
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse_line("Traceback (most recent call last):").is_err());
        assert!(parse_line(r#"{"hello": 1}"#).is_err());
    }
}
