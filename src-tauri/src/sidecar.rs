use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
    sync::oneshot,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RELEASE_EXE: &str = "polestar-sidecar.exe";
/// Longest any request may take; signing in and car commands can take tens of seconds.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);

type Reply = Result<Value, String>;
type OnEvent = Arc<dyn Fn(&str, Value) + Send + Sync>;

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
        let sidecar = exe.with_file_name("sidecar").join(RELEASE_EXE);
        if !sidecar.exists() {
            return Err(format!("Car service not found at {}", sidecar.display()));
        }
        Command::new(sidecar)
    };
    cmd.creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

/// Calls `on_line` for every line `pipe` writes, until it closes. Bytes that aren't UTF-8 are
/// replaced rather than ending the stream.
async fn each_line(pipe: impl AsyncRead + Unpin, name: &str, mut on_line: impl FnMut(&str)) {
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) => return,
            Ok(_) => on_line(String::from_utf8_lossy(&buf).trim_end()),
            Err(e) => {
                eprintln!("Can't read the car service's {name}: {e}");
                return;
            }
        }
    }
}

/// One running sidecar process, spoken to with JSON lines over stdin/stdout. It exits on its
/// own when its stdin closes, which happens when the app quits.
struct Process {
    pid: Option<u32>,
    shutting_down: AtomicBool,
    stdin: tokio::sync::Mutex<ChildStdin>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Reply>>>,
    next_id: AtomicU64,
}

#[cfg(windows)]
fn terminate_pid(pid: u32) {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
            WaitForSingleObject,
        },
    };
    // SAFETY: `pid` came from `Child::id()`; we open, terminate, wait briefly, and close it.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            let _ = TerminateProcess(handle, 0);
            let _ = WaitForSingleObject(handle, 2000);
            let _ = CloseHandle(handle);
        }
    }
}

impl Process {
    fn spawn(on_event: OnEvent) -> Result<Arc<Self>, String> {
        let mut child = launch_command()?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Can't start the car service: {e}"))?;
        let pid = child.id();
        let (Some(stdout), Some(stderr), Some(stdin)) =
            (child.stdout.take(), child.stderr.take(), child.stdin.take())
        else {
            return Err("The car service started without its pipes".into());
        };
        let me = Arc::new(Self {
            pid,
            shutting_down: AtomicBool::new(false),
            stdin: tokio::sync::Mutex::new(stdin),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        });

        let reader = me.clone();
        tauri::async_runtime::spawn(async move {
            each_line(stdout, "answers", |line| match parse_line(line) {
                Ok(Incoming::Response { id, result }) => {
                    let waiter = reader.pending.lock().expect("pending lock").remove(&id);
                    match waiter {
                        Some(tx) => {
                            // The requester gave up (timed out); nothing left to tell.
                            let _ = tx.send(result);
                        }
                        None => eprintln!("Sidecar answered unknown request {id}"),
                    }
                }
                Ok(Incoming::Event { name, data }) => on_event(&name, data),
                Err(e) => eprintln!("{e}"),
            })
            .await;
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
                .map_or_else(|e| e.to_string(), |s| s.to_string());
            eprintln!("Sidecar exited: {status}");
            if !reader.shutting_down.load(Ordering::Acquire) {
                on_event("sidecar_exited", json!({ "status": status }));
            }
        });

        tauri::async_runtime::spawn(each_line(stderr, "log", |line| {
            eprintln!("[sidecar] {line}");
        }));
        Ok(me)
    }

    fn kill(&self) {
        self.shutting_down.store(true, Ordering::Release);
        #[cfg(windows)]
        if let Some(pid) = self.pid {
            terminate_pid(pid);
        }
    }

    async fn request(&self, cmd: &str, args: Value) -> Reply {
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
        match tokio::time::timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => Err("The car service stopped".into()),
            Err(_) => {
                self.pending.lock().expect("pending lock").remove(&id);
                Err(format!(
                    "The car service didn't answer \"{cmd}\" within {} s",
                    REQUEST_TIMEOUT.as_secs()
                ))
            }
        }
    }
}

/// The Python car service. It can be restarted after it stops; requests always go to the
/// current process.
pub struct Sidecar {
    process: Mutex<Arc<Process>>,
    on_event: OnEvent,
}

impl Sidecar {
    /// Starts the process; `on_event` receives every event, plus `sidecar_exited` if it stops.
    ///
    /// # Errors
    /// Fails when the process can't be started.
    pub fn start(on_event: impl Fn(&str, Value) + Send + Sync + 'static) -> Result<Self, String> {
        let on_event: OnEvent = Arc::new(on_event);
        let process = Process::spawn(on_event.clone())?;
        Ok(Self {
            process: Mutex::new(process),
            on_event,
        })
    }

    /// Replaces a stopped process with a fresh one.
    ///
    /// # Errors
    /// Fails when the new process can't be started.
    pub fn restart(&self) -> Result<(), String> {
        let fresh = Process::spawn(self.on_event.clone())?;
        *self.process.lock().expect("process lock") = fresh;
        Ok(())
    }

    /// Sends one command and waits for its answer.
    ///
    /// # Errors
    /// Returns the sidecar's error message, or why the request couldn't be delivered or answered.
    pub async fn request(&self, cmd: &str, args: Value) -> Reply {
        let process = self.process.lock().expect("process lock").clone();
        process.request(cmd, args).await
    }

    /// Terminates the running sidecar process immediately before exit or upgrade.
    pub fn kill(&self) {
        let process = self.process.lock().expect("process lock").clone();
        process.kill();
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

    #[tokio::test]
    async fn lines_survive_bytes_that_arent_utf8() {
        let pipe: &[u8] = b"caf\xe9\nsecond\nlast without newline";
        let mut seen = Vec::new();
        each_line(pipe, "test", |l| seen.push(l.to_string())).await;
        assert_eq!(seen, ["caf\u{fffd}", "second", "last without newline"]);
    }
}
