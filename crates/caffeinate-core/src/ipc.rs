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
        socket_path(&dir).to_fs_name::<GenericFilePath>()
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
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused)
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

/// Socket file for a data directory. Unix socket paths are limited to ~104
/// bytes, so long directories use a short per-directory name in the temp dir.
#[cfg(not(windows))]
pub fn socket_path(dir: &std::path::Path) -> std::path::PathBuf {
    const MAX: usize = 100;
    let path = dir.join(SOCKET_NAME);
    if path.as_os_str().len() <= MAX {
        return path;
    }
    // FNV-1a of the directory: stable across processes, no extra dependency.
    let hash = dir
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
    std::env::temp_dir().join(format!("caffeinate-{hash:016x}.sock"))
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::socket_path;
    use std::path::Path;

    #[test]
    fn long_directories_get_a_short_stable_socket_path() {
        let long = Path::new("/tmp").join("x".repeat(150));
        let a = socket_path(&long);
        assert_eq!(a, socket_path(&long), "stable");
        assert!(a.as_os_str().len() < 104);
        assert_ne!(
            a,
            socket_path(&Path::new("/tmp").join("y".repeat(150))),
            "per directory"
        );
        let short = Path::new("/tmp/caffeinate");
        assert_eq!(
            socket_path(short),
            short.join(super::SOCKET_NAME),
            "short paths unchanged"
        );
    }
}
