//! Signed synthetic processes only: no actual editor, source query, capture or input.
#[path = "../../../src/browser_companion/auth.rs"]
mod auth;
use std::{
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    process::Command,
};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "client" {
        let mut socket = UnixStream::connect(&args[2]).unwrap();
        socket.read_exact(&mut [0]).unwrap();
        drop(socket);
        return;
    }
    let root = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let listener = UnixListener::bind(root.join("s")).unwrap();
    for (name, classic, xcode) in [
        ("neb-browser-host", true, false),
        ("impostor", false, false),
        (
            "../PlugIns/NebXcodeExtension.appex/Contents/MacOS/NebXcodeExtension",
            false,
            args.len() == 2,
        ),
    ] {
        let mut child = Command::new(root.join(name))
            .arg("client")
            .arg(root.join("s"))
            .spawn()
            .unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(auth::require_editor_sender(&stream, false).is_ok(), classic);
        assert_eq!(
            auth::require_editor_sender(&stream, true).is_ok(),
            xcode,
            "only the exact embedded signed Xcode role may connect"
        );
        assert!(
            auth::authenticate_editor(&stream, true, std::process::id() as i32).is_err(),
            "a synthetic process is not Apple Xcode"
        );
        assert!(
            auth::authenticate_editor(&stream, false, std::process::id() as i32).is_err(),
            "synthetic parent is not a signed JetBrains editor"
        );
        stream.write_all(&[1]).unwrap();
        assert!(child.wait().unwrap().success());
    }
    std::fs::remove_file(root.join("s")).unwrap();
    println!("IDE signed sender and host-identity refusal checks passed");
}
