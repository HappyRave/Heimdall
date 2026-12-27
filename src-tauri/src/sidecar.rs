use crate::logging::CAR_SERVICE;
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
/// How long the process may outlive its closed output before it is stopped.
const EXIT_GRACE: Duration = Duration::from_secs(5);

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
/// Fails on lines that are neither a response nor an event, without repeating them: they can
/// hold the car's position.
pub fn parse_line(line: &str) -> Result<Incoming, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("bad JSON from sidecar: {e}"))?;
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
    Err("sidecar line is neither an answer nor an event".into())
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
                log::error!("Can't read the car service's {name}: {e}");
                return;
            }
        }
    }
}

/// One running sidecar process, spoken to with JSON lines over stdin/stdout. It exits on its
/// own when its stdin closes, which happens when the app quits.
struct Process {
    #[cfg(windows)]
    handle: Option<KillHandle>,
    shutting_down: AtomicBool,
    stdin: tokio::sync::Mutex<ChildStdin>,
    /// `None` once its answers have ended, so a new request fails at once.
    pending: Mutex<Option<HashMap<u64, oneshot::Sender<Reply>>>>,
    next_id: AtomicU64,
}

/// A handle to the process opened right after it started. Holding it keeps Windows from giving
/// its PID to another program once it has exited.
#[cfg(windows)]
struct KillHandle(windows::Win32::Foundation::HANDLE);

// SAFETY: a process handle may be used and closed from any thread.
#[cfg(windows)]
unsafe impl Send for KillHandle {}
#[cfg(windows)]
unsafe impl Sync for KillHandle {}

#[cfg(windows)]
impl KillHandle {
    fn open(pid: u32) -> Option<Self> {
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        };
        // SAFETY: plain call; a failure is reported and leaves no handle.
        match unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) } {
            Ok(h) => Some(Self(h)),
            Err(e) => {
                log::error!("Can't hold on to the car service process: {e}");
                None
            }
        }
    }

    fn terminate(&self) {
        use windows::Win32::System::Threading::{TerminateProcess, WaitForSingleObject};
        // SAFETY: the handle is open until drop. Terminating a process that already exited fails
        // harmlessly.
        unsafe {
            let _ = TerminateProcess(self.0, 0);
            let _ = WaitForSingleObject(self.0, 2000);
        }
    }
}

#[cfg(windows)]
impl Drop for KillHandle {
    fn drop(&mut self) {
        // SAFETY: opened in `open` and closed only here.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

impl Process {
    fn spawn(mut command: Command, on_event: OnEvent) -> Result<Arc<Self>, String> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Can't start the car service: {e}"))?;
        let (Some(stdout), Some(stderr), Some(stdin)) =
            (child.stdout.take(), child.stderr.take(), child.stdin.take())
        else {
            return Err("The car service started without its pipes".into());
        };
        let me = Arc::new(Self {
            #[cfg(windows)]
            handle: child.id().and_then(KillHandle::open),
            shutting_down: AtomicBool::new(false),
            stdin: tokio::sync::Mutex::new(stdin),
            pending: Mutex::new(Some(HashMap::new())),
            next_id: AtomicU64::new(1),
        });

        let reader = me.clone();
        tauri::async_runtime::spawn(async move {
            each_line(stdout, "answers", |line| match parse_line(line) {
                Ok(Incoming::Response { id, result }) => {
                    let waiter = reader
                        .pending
                        .lock()
                        .expect("pending lock")
                        .as_mut()
                        .and_then(|p| p.remove(&id));
                    match waiter {
                        Some(tx) => {
                            // The requester gave up (timed out); nothing left to tell.
                            let _ = tx.send(result);
                        }
                        None => log::error!("Sidecar answered unknown request {id}"),
                    }
                }
                Ok(Incoming::Event { name, data }) => on_event(&name, data),
                Err(e) => log::error!("{e}"),
            })
            .await;
            let waiting = reader
                .pending
                .lock()
                .expect("pending lock")
                .take()
                .unwrap_or_default();
            for (_, tx) in waiting {
                let _ = tx.send(Err("The car service stopped".into()));
            }
            // Its answers have ended; one that lingers without them is no use, so it's stopped.
            if tokio::time::timeout(EXIT_GRACE, child.wait())
                .await
                .is_err()
                && let Err(e) = child.start_kill()
            {
                log::error!("Can't stop the silent car service: {e}");
            }
            let status = child
                .wait()
                .await
                .map_or_else(|e| e.to_string(), |s| s.to_string());
            log::info!("Sidecar exited: {status}");
            if !reader.shutting_down.load(Ordering::Acquire) {
                on_event("sidecar_exited", json!({ "status": status }));
            }
        });

        tauri::async_runtime::spawn(each_line(stderr, "log", |line| {
            log::info!(target: CAR_SERVICE, "{line}");
        }));
        Ok(me)
    }

    fn kill(&self) {
        self.shutting_down.store(true, Ordering::Release);
        #[cfg(windows)]
        if let Some(handle) = &self.handle {
            handle.terminate();
        }
    }

    fn forget(&self, id: u64) {
        if let Some(p) = self.pending.lock().expect("pending lock").as_mut() {
            p.remove(&id);
        }
    }

    async fn request(&self, cmd: &str, args: Value) -> Reply {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        match self.pending.lock().expect("pending lock").as_mut() {
            Some(p) => p.insert(id, tx),
            None => return Err("The car service stopped".into()),
        };
        let line = json!({ "id": id, "cmd": cmd, "args": args }).to_string() + "\n";
        let written = {
            let mut stdin = self.stdin.lock().await;
            match stdin.write_all(line.as_bytes()).await {
                Ok(()) => stdin.flush().await,
                Err(e) => Err(e),
            }
        };
        if let Err(e) = written {
            self.forget(id);
            return Err(format!("The car service isn't running ({e})"));
        }
        match tokio::time::timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => Err("The car service stopped".into()),
            Err(_) => {
                self.forget(id);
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
    launch: fn() -> Result<Command, String>,
    on_event: OnEvent,
}

impl Sidecar {
    /// Starts the process; `on_event` receives every event, plus `sidecar_exited` if it stops.
    ///
    /// # Errors
    /// Fails when the process can't be started.
    pub fn start(on_event: impl Fn(&str, Value) + Send + Sync + 'static) -> Result<Self, String> {
        Self::launched_by(launch_command, on_event)
    }

    fn launched_by(
        launch: fn() -> Result<Command, String>,
        on_event: impl Fn(&str, Value) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let on_event: OnEvent = Arc::new(on_event);
        let process = Process::spawn(launch()?, on_event.clone())?;
        Ok(Self {
            process: Mutex::new(process),
            launch,
            on_event,
        })
    }

    /// Replaces a stopped process with a fresh one.
    ///
    /// # Errors
    /// Fails when the new process can't be started.
    pub fn restart(&self) -> Result<(), String> {
        let fresh = Process::spawn((self.launch)()?, self.on_event.clone())?;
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

    #[test]
    fn an_unreadable_line_is_not_repeated_in_the_error() {
        for line in [r#"{"lat": 50.82"#, r#"{"lat": 50.82}"#] {
            let e = parse_line(line).unwrap_err();
            assert!(!e.contains("50.82"), "{e}");
        }
    }

    #[tokio::test]
    async fn lines_survive_bytes_that_arent_utf8() {
        let pipe: &[u8] = b"caf\xe9\nsecond\nlast without newline";
        let mut seen = Vec::new();
        each_line(pipe, "test", |l| seen.push(l.to_string())).await;
        assert_eq!(seen, ["caf\u{fffd}", "second", "last without newline"]);
    }

    /// A stand-in car service that speaks the same JSON lines.
    const FAKE: &str = r#"
import json, os, sys, time
for line in sys.stdin:
    r = json.loads(line)
    cmd = r["cmd"]
    if cmd == "echo":
        print(json.dumps({"id": r["id"], "ok": True, "data": r["args"]}), flush=True)
    elif cmd == "fail":
        print(json.dumps({"id": r["id"], "ok": False, "error": "The car is offline"}), flush=True)
    elif cmd == "event":
        print(json.dumps({"event": "battery", "data": {"soc": 41}}), flush=True)
        print(json.dumps({"id": r["id"], "ok": True, "data": None}), flush=True)
    elif cmd == "die":
        sys.exit(3)
    elif cmd == "linger":
        os.close(1)
        time.sleep(120)
"#;

    fn fake() -> Result<Command, String> {
        let mut c = Command::new("python");
        c.args(["-c", FAKE]);
        Ok(c)
    }

    type Events = Arc<Mutex<Vec<(String, Value)>>>;

    fn start_fake() -> (Sidecar, Events) {
        let events: Events = Arc::default();
        let seen = events.clone();
        let sidecar = Sidecar::launched_by(fake, move |name, data| {
            seen.lock().unwrap().push((name.to_string(), data));
        })
        .expect("python must be on PATH for the sidecar tests");
        (sidecar, events)
    }

    async fn wait_for(events: &Events, name: &str, within: Duration) -> Value {
        let deadline = tokio::time::Instant::now() + within;
        loop {
            if let Some((_, data)) = events.lock().unwrap().iter().find(|(n, _)| n == name) {
                return data.clone();
            }
            assert!(tokio::time::Instant::now() < deadline, "no {name} event");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    #[tokio::test]
    async fn requests_get_their_own_answers() {
        let (sidecar, _) = start_fake();
        let (a, b) = tokio::join!(
            sidecar.request("echo", json!({"n": 1})),
            sidecar.request("echo", json!({"n": 2}))
        );
        assert_eq!((a, b), (Ok(json!({"n": 1})), Ok(json!({"n": 2}))));
        assert_eq!(
            sidecar.request("fail", json!({})).await,
            Err("The car is offline".into())
        );
        sidecar.kill();
    }

    #[tokio::test]
    async fn events_reach_the_app() {
        let (sidecar, events) = start_fake();
        sidecar.request("event", json!({})).await.unwrap();
        assert_eq!(
            wait_for(&events, "battery", Duration::from_secs(5)).await,
            json!({"soc": 41})
        );
        sidecar.kill();
    }

    #[tokio::test]
    async fn a_crash_fails_the_waiting_request_and_can_be_restarted() {
        let (sidecar, events) = start_fake();
        assert_eq!(
            sidecar.request("die", json!({})).await,
            Err("The car service stopped".into())
        );
        let exited = wait_for(&events, "sidecar_exited", Duration::from_secs(5)).await;
        assert!(exited["status"].as_str().unwrap().contains('3'), "{exited}");
        sidecar.restart().unwrap();
        assert_eq!(sidecar.request("echo", json!(7)).await, Ok(json!(7)));
        sidecar.kill();
    }

    #[tokio::test]
    async fn a_service_that_goes_silent_but_lingers_is_stopped() {
        let (sidecar, events) = start_fake();
        assert!(sidecar.request("linger", json!({})).await.is_err());
        // Still alive but deaf: a request now fails at once instead of waiting out its timeout.
        let late = tokio::time::timeout(Duration::from_secs(2), sidecar.request("echo", json!({})))
            .await
            .expect("a request to a deaf service must not wait");
        assert_eq!(late, Err("The car service stopped".into()));
        wait_for(
            &events,
            "sidecar_exited",
            EXIT_GRACE + Duration::from_secs(5),
        )
        .await;
    }

    #[tokio::test]
    async fn a_deliberate_kill_is_not_reported_as_a_crash() {
        let (sidecar, events) = start_fake();
        sidecar.request("echo", json!({})).await.unwrap();
        sidecar.kill();
        assert!(sidecar.request("echo", json!({})).await.is_err());
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .all(|(n, _)| n != "sidecar_exited")
        );
    }
}
