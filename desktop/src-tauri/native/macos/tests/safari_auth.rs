//! Synthetic embedded-extension peer fixture. No Safari, App Group, capture or desktop input.
#[path = "../../../src/browser_companion/auth.rs"]
mod auth;
use std::{
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    process::Command,
};
fn own_launch_ms() -> u64 {
    unsafe extern "C" {
        fn proc_pidinfo(
            pid: i32,
            flavor: i32,
            arg: u64,
            buffer: *mut std::ffi::c_void,
            size: i32,
        ) -> i32;
    }
    // SDK PROC_PIDTBSDINFO: start seconds/microseconds are the final two u64 fields.
    let mut info = [0u8; 136];
    assert_eq!(
        unsafe {
            proc_pidinfo(
                std::process::id() as i32,
                3,
                0,
                info.as_mut_ptr().cast(),
                info.len() as i32,
            )
        },
        136
    );
    u64::from_ne_bytes(info[120..128].try_into().unwrap()) * 1000
        + u64::from_ne_bytes(info[128..136].try_into().unwrap()) / 1000
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "client" {
        let mut stream = UnixStream::connect(&args[2]).unwrap();
        let mut done = [0];
        stream.read_exact(&mut done).unwrap();
        return;
    }
    let child_path = PathBuf::from(&args[2]);
    let socket = PathBuf::from(&args[3]);
    let listener = UnixListener::bind(&socket).unwrap();
    let mut child = Command::new(child_path)
        .arg("client")
        .arg(&socket)
        .spawn()
        .unwrap();
    let (mut stream, _) = listener.accept().unwrap();
    let expected = args[1] == "accept" || args[1] == "forged-safari";
    assert_eq!(
        auth::authenticate_safari_extension(&stream).is_ok(),
        expected
    );
    assert!(
        auth::authenticate_host(&stream).is_err(),
        "Safari may not inherit the classic native-host role"
    );
    // Neither this test app nor the ad-hoc fake Safari is Apple platform Safari code.
    assert!(
        auth::authenticate_safari_browser(&stream, std::process::id() as i32, own_launch_ms())
            .is_err()
    );
    stream.write_all(&[1]).unwrap();
    assert!(child.wait().unwrap().success());
    std::fs::remove_file(socket).unwrap();
    println!("Safari embedded-peer role smoke passed");
}
