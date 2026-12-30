//! Local-socket protocol between `caffeinatectl` and the tray app: one JSON
//! [`Command`] line in, one JSON [`Response`] line out. Unix uses a socket file
//! (mode 0600) in a private directory (0700, owned by the user: the config
//! directory, or `<temp>/caffeinate-<uid>` for long paths); Windows uses a named pipe.

use crate::{Command, Response, SOCKET_NAME};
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
        let dir = crate::ConfigStore::default_dir();
        ensure_private_dir(&dir, true)?;
        let path = socket_path(&dir);
        if let Some(parent) = path.parent().filter(|parent| *parent != dir) {
            ensure_private_dir(parent, false)?;
        }
        path.to_fs_name::<GenericFilePath>()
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
    // So o dono conecta: o arquivo do socket passa a 0600 (o macOS nao deixa fixar o modo antes do bind,
    // e o diretorio 0700 ja barra os outros usuarios durante essa janela).
    #[cfg(unix)]
    restrict_socket_file(&socket_path(&crate::ConfigStore::default_dir()))?;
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

/// A directory only this user can enter: created `0700` when missing, then
/// (always, also right after creating it, so a path another process won the race
/// to create is never trusted) checked: a real directory, owned by this user,
/// loose `group`/`other` bits removed. Another user's directory is refused
/// instead of used (a shared `/tmp` is where a squatter would plant one).
///
/// `follow_user_symlink`: the user's own config directory may be a symlink (a
/// dotfiles manager); it is resolved and the checks apply to the real target.
/// The shared-temp fallback directory never follows a symlink.
#[cfg(unix)]
fn ensure_private_dir(dir: &std::path::Path, follow_user_symlink: bool) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let is_symlink = std::fs::symlink_metadata(dir)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false);
    let resolved;
    let dir = if follow_user_symlink && is_symlink {
        resolved = std::fs::canonicalize(dir)?;
        resolved.as_path()
    } else {
        dir
    };
    match std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    verify_private_dir(dir)
}

#[cfg(unix)]
fn verify_private_dir(dir: &std::path::Path) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let meta = std::fs::symlink_metadata(dir)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a plain directory", dir.display()),
        ));
    }
    // SAFETY: geteuid has no preconditions and cannot fail.
    if meta.uid() != unsafe { libc::geteuid() } {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} is owned by another user", dir.display()),
        ));
    }
    if meta.mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Socket file mode 0600 (only the owner may connect).
#[cfg(unix)]
fn restrict_socket_file(path: &std::path::Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// Socket file for a data directory. Unix socket paths are limited to ~104
/// bytes, so long directories use a short per-directory name inside a private
/// per-user directory of the temp dir (`caffeinate-<uid>`).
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
    // SAFETY: geteuid has no preconditions and cannot fail.
    let uid = unsafe { libc::geteuid() };
    std::env::temp_dir()
        .join(format!("caffeinate-{uid}"))
        .join(format!("caffeinate-{hash:016x}.sock"))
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

    #[test]
    fn long_directory_sockets_live_in_a_per_user_directory() {
        let long = Path::new("/tmp").join("z".repeat(150));
        let path = socket_path(&long);
        let parent = path.parent().expect("parent");
        // SAFETY: geteuid has no preconditions and cannot fail.
        let uid = unsafe { libc::geteuid() };
        assert_eq!(
            parent.file_name().and_then(|n| n.to_str()),
            Some(format!("caffeinate-{uid}").as_str())
        );
    }

    #[test]
    fn private_dir_is_created_0700_and_loose_modes_are_tightened() {
        use super::ensure_private_dir;
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().expect("tempdir");
        let fresh = base.path().join("a").join("b");
        ensure_private_dir(&fresh, false).expect("create");
        for dir in [&fresh, fresh.parent().expect("parent")] {
            let mode = std::fs::metadata(dir).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{}", dir.display());
        }
        for loose in [0o755, 0o705, 0o770, 0o777] {
            std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(loose)).expect("chmod");
            ensure_private_dir(&fresh, false).expect("tighten");
            let mode = std::fs::metadata(&fresh).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "from {loose:o}");
        }
        ensure_private_dir(&fresh, false).expect("idempotent");
    }

    #[test]
    fn private_dir_refuses_symlinks_and_plain_files() {
        use super::ensure_private_dir;
        let base = tempfile::tempdir().expect("tempdir");
        let real = base.path().join("real");
        std::fs::create_dir(&real).expect("dir");
        let link = base.path().join("link");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        assert!(ensure_private_dir(&link, false).is_err(), "symlink to a directory");
        let file = base.path().join("file");
        std::fs::write(&file, b"x").expect("file");
        assert!(ensure_private_dir(&file, true).is_err(), "plain file");
    }

    #[test]
    fn the_socket_file_is_restricted_to_0600() {
        use super::restrict_socket_file;
        use interprocess::local_socket::{prelude::*, GenericFilePath, ListenerOptions};
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().expect("tempdir");
        let path = base.path().join("s.sock");
        let name = path.clone().to_fs_name::<GenericFilePath>().expect("name");
        let _listener = ListenerOptions::new().name(name).create_sync().expect("listener");
        restrict_socket_file(&path).expect("restrict");
        let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn private_dir_refuses_a_directory_owned_by_another_user() {
        use super::ensure_private_dir;
        // SAFETY: geteuid has no preconditions and cannot fail.
        if unsafe { libc::geteuid() } == 0 {
            return; // como root "/" e dele: o teste so faz sentido para um usuario comum
        }
        // "/" e do root: tem de ser recusado ANTES de qualquer chmod.
        let error = ensure_private_dir(Path::new("/"), false).expect_err("another user's dir");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(
            error.to_string().contains("owned by another user"),
            "refused for the owner, not by a later chmod failure: {error}"
        );
    }

    #[test]
    fn two_threads_creating_the_same_private_dir_both_succeed_and_leave_it_0700() {
        use super::ensure_private_dir;
        use std::os::unix::fs::PermissionsExt;
        for round in 0..20 {
            let base = tempfile::tempdir().expect("tempdir");
            let dir = base.path().join(format!("race-{round}")).join("d");
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let handles: Vec<_> = (0..2)
                .map(|_| {
                    let (dir, barrier) = (dir.clone(), barrier.clone());
                    std::thread::spawn(move || {
                        barrier.wait();
                        ensure_private_dir(&dir, false)
                    })
                })
                .collect();
            for handle in handles {
                handle.join().expect("thread").expect("ensure");
            }
            let mode = std::fs::metadata(&dir).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }
    }

    #[test]
    fn a_user_config_symlink_is_resolved_and_the_real_target_is_checked_and_tightened() {
        use super::ensure_private_dir;
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().expect("tempdir");
        let target = base.path().join("dotfiles").join("caffeinate");
        std::fs::create_dir_all(&target).expect("target");
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let link = base.path().join("config-link");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        ensure_private_dir(&link, true).expect("follows the user's own symlink");
        let mode = std::fs::metadata(&target).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "the real target is the one tightened");
        assert!(
            std::fs::symlink_metadata(&link).expect("meta").file_type().is_symlink(),
            "the link itself stays a link"
        );
        assert!(
            ensure_private_dir(&link, false).is_err(),
            "the shared-temp fallback never follows a symlink"
        );
    }

    #[test]
    fn a_dangling_config_symlink_is_refused() {
        use super::ensure_private_dir;
        let base = tempfile::tempdir().expect("tempdir");
        let link = base.path().join("dangling");
        std::os::unix::fs::symlink(base.path().join("nao-existe"), &link).expect("symlink");
        assert!(ensure_private_dir(&link, true).is_err());
    }
}
