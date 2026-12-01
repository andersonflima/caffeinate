//! Local-socket protocol between `caffeinatectl` and the tray app: one JSON
//! [`Command`] line in, one JSON [`Response`] line out. Unix uses a socket file
//! in the config directory (user-only); Windows uses a named pipe.

use crate::{Command, ConfigStore, Response, SOCKET_NAME};
use interprocess::local_socket::{prelude::*, ListenerOptions, Name, Stream};
use std::io::{self, BufRead, BufReader, Write};

/// The socket name for this user.
pub fn socket_name() -> io::Result<Name<'static>> {
    #[cfg(windows)]
    {
        use interprocess::local_socket::GenericNamespaced;
        SOCKET_NAME.to_ns_name::<GenericNamespaced>()
    }
    #[cfg(not(windows))]
    {
        use interprocess::local_socket::GenericFilePath;
        let dir = ConfigStore::default_dir();
        std::fs::create_dir_all(&dir)?;
        dir.join(SOCKET_NAME).to_fs_name::<GenericFilePath>()
    }
}

/// Sends `command` to the running app and waits for its reply.
/// `ErrorKind::NotFound`/`ConnectionRefused` mean the app is not running.
pub fn request(command: &Command) -> io::Result<Response> {
    let stream = Stream::connect(socket_name()?)?;
    let mut reader = BufReader::new(stream);
    let mut line = serde_json::to_string(command).map_err(io::Error::other)?;
    line.push('\n');
    reader.get_mut().write_all(line.as_bytes())?;
    let mut reply = String::new();
    reader.read_line(&mut reply)?;
    serde_json::from_str(&reply).map_err(io::Error::other)
}

/// True when `error` means "nobody is listening".
pub fn is_not_running(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

/// Serves requests on a background thread until the process exits.
pub fn serve(handler: impl Fn(Command) -> Response + Send + 'static) -> io::Result<()> {
    let listener = ListenerOptions::new()
        .name(socket_name()?)
        .try_overwrite(true)
        .create_sync()?;
    std::thread::Builder::new()
        .name("caffeinate-ipc".into())
        .spawn(move || {
            for conn in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(conn);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let response = match serde_json::from_str::<Command>(&line) {
                    Ok(command) => handler(command),
                    Err(e) => Response {
                        ok: false,
                        message: format!("invalid request: {e}"),
                        status: None,
                    },
                };
                if let Ok(mut json) = serde_json::to_string(&response) {
                    json.push('\n');
                    let _ = reader.get_mut().write_all(json.as_bytes());
                }
            }
        })?;
    Ok(())
}
