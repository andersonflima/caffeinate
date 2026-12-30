//! O `serve` de verdade (nao so as funcoes soltas): deixa o diretorio de dados 0700 e o socket 0600,
//! continua respondendo ao dono e mantem os modos ao reiniciar sobre o socket antigo.
//! Ideia e primeiro esboco da revisao da Helena (caffeinate#7); mata os mutantes que tiram a
//! restricao do socket ou o diretorio privado de dentro do `serve`.
#![cfg(all(feature = "ipc", unix))]

use caffeinate_core::ipc;
use caffeinate_core::{Command, Response};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

fn ok_handler(_: Command) -> Response {
    Response {
        ok: true,
        message: String::new(),
        status: None,
    }
}

#[test]
fn serve_makes_a_private_dir_and_a_0600_socket_and_the_owner_still_connects() {
    let base = tempfile::tempdir().expect("tempdir");
    let dir = base.path().join("dados");
    std::fs::create_dir(&dir).expect("dir");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o705)).expect("chmod");
    // Este arquivo de teste tem um unico teste: ninguem mais le o ambiente em paralelo.
    std::env::set_var("CAFFEINATE_DATA_DIR", &dir);

    ipc::serve(ok_handler).expect("serve");
    assert_eq!(mode(&dir), 0o700, "the loose data dir was tightened");
    let socket = ipc::socket_path(&dir);
    assert_eq!(mode(&socket), 0o600, "the real listener's socket is 0600");
    let reply = ipc::request(&Command::Resume).expect("the owner still connects");
    assert!(reply.ok);

    // reiniciar (try_overwrite) sobre o socket antigo mantem os modos
    ipc::serve(ok_handler).expect("serve again");
    assert_eq!(mode(&socket), 0o600);
    assert_eq!(mode(&dir), 0o700);
    assert!(ipc::request(&Command::Resume).expect("connects after the restart").ok);
}
