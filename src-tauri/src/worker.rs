//! The controller thread. It owns the keep-awake backend (Windows execution
//! state is per thread) and the sensors; everything else talks to it through
//! [`Worker`] messages.

use crate::view::View;
use caffeinate_core::{Command, ConfigStore, Controller, Lang, Response};
use caffeinate_platform::{resolve_executable, OsKeepAwake, OsSensors};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::{OffsetDateTime, UtcOffset};

/// How often sensors are re-read (processes are throttled further in OsSensors).
const TICK: Duration = Duration::from_secs(2);

enum Message {
    Command(Command, Sender<Response>),
    Shutdown(Sender<()>),
}

/// Handle to the controller thread. Cheap to clone.
#[derive(Clone)]
pub struct Worker {
    tx: Sender<Message>,
    view: Arc<Mutex<View>>,
}

/// Local time with the current UTC offset (chrono is safe with many threads,
/// unlike `time`'s local offset lookup on Unix).
pub fn now_local() -> OffsetDateTime {
    let seconds = chrono::Local::now().offset().local_minus_utc();
    let offset = UtcOffset::from_whole_seconds(seconds).unwrap_or(UtcOffset::UTC);
    OffsetDateTime::now_utc().to_offset(offset)
}

impl Worker {
    /// Starts the thread; `on_change` runs on it whenever the view changes.
    pub fn start(lang: Lang, on_change: impl Fn(&View) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let view = Arc::new(Mutex::new(View::empty(lang)));
        let shared = Arc::clone(&view);
        let spawned = std::thread::Builder::new()
            .name("caffeinate-controller".into())
            .spawn(move || run(rx, lang, shared, on_change));
        if let Err(e) = spawned {
            eprintln!("caffeinate: controller thread not started: {e}");
        }
        Self { tx, view }
    }

    /// Sends a command and waits (up to 5 s) for the reply.
    pub fn send(&self, command: Command) -> Response {
        let (reply_tx, reply_rx) = mpsc::channel();
        let failed = |message: &str| Response {
            ok: false,
            message: message.to_owned(),
            status: None,
        };
        if self.tx.send(Message::Command(command, reply_tx)).is_err() {
            return failed("controller stopped");
        }
        reply_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| failed("controller timeout"))
    }

    /// Releases every hold and stops the thread (waits up to 3 s).
    pub fn shutdown(&self) {
        let (done_tx, done_rx) = mpsc::channel();
        if self.tx.send(Message::Shutdown(done_tx)).is_ok() {
            let _ = done_rx.recv_timeout(Duration::from_secs(3));
        }
    }

    pub fn view(&self) -> View {
        self.view
            .lock()
            .map(|v| v.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }
}

fn run(rx: Receiver<Message>, lang: Lang, shared: Arc<Mutex<View>>, on_change: impl Fn(&View)) {
    let mut controller = Controller::new(
        ConfigStore::default_store(),
        OsKeepAwake::new(),
        OsSensors::new(),
        lang,
    );
    let publish = |controller: &Controller<OsKeepAwake, OsSensors>, force: bool| {
        let view = View::build(controller, now_local());
        let mut current = shared.lock().unwrap_or_else(|e| e.into_inner());
        if force || *current != view {
            *current = view.clone();
            drop(current);
            on_change(&view);
        }
    };
    controller.tick(now_local());
    publish(&controller, true);

    loop {
        match rx.recv_timeout(TICK) {
            Ok(Message::Command(command, reply)) => {
                controller.sensors_mut().invalidate();
                let response = match command {
                    Command::Import { path, options } => match std::fs::read_to_string(&path) {
                        Ok(text) => {
                            controller.import_with(&text, options, resolve_executable, now_local())
                        }
                        Err(e) => Response {
                            ok: false,
                            message: format!("{path}: {e}"),
                            status: None,
                        },
                    },
                    other => controller.handle(other, now_local()),
                };
                let _ = reply.send(response);
                publish(&controller, false);
            }
            Ok(Message::Shutdown(done)) => {
                controller.shutdown(now_local());
                let _ = done.send(());
                return;
            }
            Err(RecvTimeoutError::Timeout) => {
                controller.tick(now_local());
                publish(&controller, false);
            }
            Err(RecvTimeoutError::Disconnected) => {
                controller.shutdown(now_local());
                return;
            }
        }
    }
}
