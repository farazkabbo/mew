//! Installed native-messaging relay. It never invokes a shell, HTTP, Keychain or arbitrary file.
#[cfg(target_os = "macos")]
#[path = "../browser_companion/auth.rs"]
mod auth;
#[allow(dead_code)]
#[path = "../browser_companion/protocol.rs"]
mod protocol;
#[cfg(target_os = "macos")]
fn relay() -> Result<(), ()> {
    use protocol::{HostConfig, HostHello, Message, VERSION};
    use std::{io, net::Shutdown, os::unix::net::UnixStream, path::PathBuf};
    let config: HostConfig =
        serde_json::from_str(include_str!("../../browser-companion.json")).map_err(|_| ())?;
    let args = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| ()))
        .collect::<Result<Vec<_>, _>>()?;
    let origin = config.caller(&args).map_err(|_| ())?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(())?;
    let path = home.join("Library/Application Support/app.mew.desktop/browser.sock");
    let mut socket = UnixStream::connect(path).map_err(|_| ())?;
    auth::authenticate_server(&socket).map_err(|_| ())?;
    protocol::write_message(
        &mut socket,
        &Message::HostHello(HostHello {
            version: VERSION,
            origin,
        }),
    )
    .map_err(|_| ())?;
    let mut outbound = socket.try_clone().map_err(|_| ())?;
    std::thread::Builder::new()
        .name("neb-browser-host-input".into())
        .spawn(move || {
            let mut input = io::stdin().lock();
            while let Ok(Some(message)) = protocol::read_message(&mut input) {
                if !matches!(
                    message,
                    Message::Hello(_) | Message::Pair(_) | Message::Response(_)
                ) {
                    break;
                }
                if protocol::write_message(&mut outbound, &message).is_err() {
                    break;
                }
            }
            let _ = outbound.shutdown(Shutdown::Both);
        })
        .map_err(|_| ())?;
    let mut output = io::stdout().lock();
    let result = (|| {
        while let Some(message) = protocol::read_message(&mut socket).map_err(|_| ())? {
            if !matches!(message, Message::Request(_)) {
                return Err(());
            }
            protocol::write_message(&mut output, &message).map_err(|_| ())?;
        }
        Ok(())
    })();
    let _ = socket.shutdown(Shutdown::Both);
    result
}
#[cfg(target_os = "macos")]
#[allow(dead_code)] // Shared protocol: the relay validates directions; the broker reads fields.
#[path = "../ide_companion/protocol.rs"]
mod editor_protocol;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../screen/secret.rs"]
mod editor_secret;
#[cfg(target_os = "macos")]
fn editor_relay(source: Option<&str>) -> Result<(), ()> {
    use editor_protocol as wire;
    use std::{
        io::{self, Write},
        net::Shutdown,
        os::unix::net::UnixStream,
        path::PathBuf,
        time::{Duration, Instant},
    };
    let flag = match source {
        Some("nova") => "--nova-editor",
        Some("macvim") => "--macvim-editor",
        None => "--editor",
        _ => return Err(()),
    };
    if std::env::args_os().skip(1).collect::<Vec<_>>() != [std::ffi::OsString::from(flag)] {
        return Err(());
    }
    // Stdin/stdout are pipes owned by the invoking IDE. A watchdog bounds even a malicious
    // stalled pipe: this one-shot helper never retries or remains alive with replacement text.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(6));
        std::process::exit(1);
    });
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(())?;
    let mut socket =
        UnixStream::connect(home.join("Library/Application Support/app.mew.desktop/ide.sock"))
            .map_err(|_| ())?;
    auth::authenticate_server(&socket).map_err(|_| ())?;
    if let Some(source) = source {
        let pid = match source {
            "nova" => auth::own_nova_host_pid(),
            "macvim" => auth::own_macvim_host_pid(),
            _ => return Err(()),
        }
        .map_err(|_| ())?;
        wire::write(
            &mut io::stdout().lock(),
            &serde_json::json!({"type":"host","version":1,"idePid":pid}),
        )
        .map_err(|_| ())?;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| ())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| ())?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    for stage in 0..3 {
        if Instant::now() >= deadline {
            return Err(());
        }
        let mut bytes = wire::read_frame(&mut input).map_err(|_| ())?;
        let incoming = serde_json::from_slice::<wire::Incoming>(&bytes).map_err(|_| ())?;
        let valid = matches!(
            (stage, incoming),
            (0, wire::Incoming::Hello { .. })
                | (1, wire::Incoming::Ready { .. })
                | (2, wire::Incoming::Result { .. })
        );
        if !valid {
            return Err(());
        }
        socket
            .write_all(&(bytes.len() as u32).to_le_bytes())
            .and_then(|_| socket.write_all(&bytes))
            .map_err(|_| ())?;
        for b in &mut bytes {
            unsafe { std::ptr::write_volatile(b, 0) }
        }
        if stage == 2 {
            break;
        }
        let bytes =
            editor_secret::SecretBytes::from_vec(wire::read_frame(&mut socket).map_err(|_| ())?);
        #[derive(serde::Deserialize)]
        struct Kind<'a> {
            #[serde(rename = "type", borrow)]
            kind: &'a str,
        }
        let kind = serde_json::from_slice::<Kind<'_>>(bytes.as_slice()).map_err(|_| ())?;
        let rejected = kind.kind == "reject";
        if !rejected && kind.kind != if stage == 0 { "offer" } else { "commit" } {
            return Err(());
        }
        output
            .write_all(&(bytes.len() as u32).to_le_bytes())
            .and_then(|_| output.write_all(bytes.as_slice()))
            .and_then(|_| output.flush())
            .map_err(|_| ())?;
        if rejected {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
    Ok(())
}
#[cfg(target_os = "macos")]
fn editor_watch(macvim: bool) -> Result<(), ()> {
    use std::{
        io::{self, Write},
        os::unix::net::UnixStream,
        path::PathBuf,
        time::Duration,
    };
    let flag = if macvim {
        "--macvim-watch"
    } else {
        "--editor-watch"
    };
    if std::env::args_os().skip(1).collect::<Vec<_>>() != [std::ffi::OsString::from(flag)] {
        return Err(());
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(25));
        std::process::exit(1);
    });
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(())?;
    let mut socket =
        UnixStream::connect(home.join("Library/Application Support/app.mew.desktop/ide.sock"))
            .map_err(|_| ())?;
    auth::authenticate_server(&socket).map_err(|_| ())?;
    if macvim {
        let pid = auth::own_macvim_host_pid().map_err(|_| ())?;
        editor_protocol::write(
            &mut io::stdout().lock(),
            &serde_json::json!({"type":"host","version":1,"idePid":pid}),
        )
        .map_err(|_| ())?;
    }
    socket
        .set_read_timeout(Some(Duration::from_secs(22)))
        .map_err(|_| ())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(1)))
        .map_err(|_| ())?;
    let request = editor_protocol::read_frame(&mut io::stdin().lock()).map_err(|_| ())?;
    if !matches!(
        serde_json::from_slice::<editor_protocol::Incoming>(&request),
        Ok(editor_protocol::Incoming::Watch { version: 1, .. })
    ) {
        return Err(());
    }
    socket
        .write_all(&(request.len() as u32).to_le_bytes())
        .and_then(|_| socket.write_all(&request))
        .map_err(|_| ())?;
    let response = editor_protocol::read_frame(&mut socket).map_err(|_| ())?;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Availability {
        r#type: String,
        version: u32,
        available: u8,
        edit: String,
    }
    let value: Availability = serde_json::from_slice(&response).map_err(|_| ())?;
    if value.r#type != "availability"
        || value.version != 1
        || value.available > 1
        || (value.available == 1 && !editor_protocol::id(&value.edit))
        || (value.available == 0 && !value.edit.is_empty())
    {
        return Err(());
    }
    let mut output = io::stdout().lock();
    output
        .write_all(&(response.len() as u32).to_le_bytes())
        .and_then(|_| output.write_all(&response))
        .and_then(|_| output.flush())
        .map_err(|_| ())
}
#[cfg(target_os = "macos")]
fn editor_rewrite(source: &str) -> Result<(), ()> {
    use std::{io, os::unix::net::UnixStream, path::PathBuf, time::Duration};
    let (flag, pid) = match source {
        "nova" => ("--nova-rewrite", auth::own_nova_host_pid()),
        "macvim" => ("--macvim-rewrite", auth::own_macvim_host_pid()),
        _ => return Err(()),
    };
    let pid = pid.map_err(|_| ())?;
    if std::env::args_os().skip(1).collect::<Vec<_>>() != [std::ffi::OsString::from(flag)] {
        return Err(());
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(140));
        std::process::exit(1);
    });
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or(())?;
    let mut socket =
        UnixStream::connect(home.join("Library/Application Support/app.mew.desktop/ide.sock"))
            .map_err(|_| ())?;
    auth::authenticate_server(&socket).map_err(|_| ())?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    editor_protocol::write(
        &mut output,
        &serde_json::json!({"type":"host","version":1,"idePid":pid}),
    )
    .map_err(|_| ())?;
    rewrite_exchange(&mut input, &mut output, &mut socket)
}

/// The authenticated native relay and the fixture use the same bounded phase forwarder.
#[cfg(target_os = "macos")]
fn rewrite_exchange(
    input: &mut impl std::io::Read,
    output: &mut impl std::io::Write,
    socket: &mut std::os::unix::net::UnixStream,
) -> Result<(), ()> {
    use std::{
        io::{Read, Write},
        time::Duration,
    };

    fn relay_frame(
        reader: &mut impl Read,
        writer: &mut impl Write,
        expected: &str,
        accept_reject: bool,
    ) -> Result<bool, ()> {
        #[derive(serde::Deserialize)]
        struct Kind<'a> {
            #[serde(rename = "type", borrow)]
            kind: &'a str,
        }
        let bytes = editor_secret::SecretBytes::from_vec(
            editor_protocol::read_frame(reader).map_err(|_| ())?,
        );
        let message = serde_json::from_slice::<Kind<'_>>(bytes.as_slice()).map_err(|_| ())?;
        let rejected = accept_reject && message.kind == "reject";
        if !rejected && message.kind != expected {
            return Err(());
        }
        writer
            .write_all(&(bytes.len() as u32).to_le_bytes())
            .and_then(|_| writer.write_all(bytes.as_slice()))
            .and_then(|_| writer.flush())
            .map_err(|_| ())?;
        Ok(!rejected)
    }
    for (sent, reply, timeout) in [
        ("rewrite", "selectionRequest", 5),
        ("selection", "arm", 5),
        ("armed", "resume", 35),
        ("current", "verify", 5),
        ("current", "verify", 5),
        ("current", "offer", 95),
        ("ready", "commit", 5),
        ("result", "", 5),
    ] {
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|_| ())?;
        relay_frame(input, socket, sent, false)?;
        if reply.is_empty() {
            break;
        }
        socket
            .set_read_timeout(Some(Duration::from_secs(timeout)))
            .map_err(|_| ())?;
        if !relay_frame(socket, output, reply, true)? {
            break;
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod rewrite_tests {
    use super::*;
    use std::{io::Cursor, os::unix::net::UnixStream};

    #[test]
    fn actual_relay_forwards_both_send_guards_before_the_offer() {
        let sent = [
            "rewrite",
            "selection",
            "armed",
            "current",
            "current",
            "current",
            "ready",
            "result",
        ];
        let replies = [
            "selectionRequest",
            "arm",
            "resume",
            "verify",
            "verify",
            "offer",
            "commit",
        ];
        let mut input = Cursor::new(Vec::new());
        for (index, kind) in sent.iter().enumerate() {
            editor_protocol::write(&mut input, &serde_json::json!({"type":kind, "step":index}))
                .unwrap();
        }
        input.set_position(0);
        let (mut relay, mut broker) = UnixStream::pair().unwrap();
        let peer = std::thread::spawn(move || {
            for (index, kind) in sent.iter().enumerate() {
                let bytes = editor_protocol::read_frame(&mut broker).unwrap();
                let observed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(observed, serde_json::json!({"type":kind, "step":index}));
                if let Some(reply) = replies.get(index) {
                    editor_protocol::write(
                        &mut broker,
                        &serde_json::json!({"type":reply, "step":index}),
                    )
                    .unwrap();
                }
            }
        });
        let mut output = Cursor::new(Vec::new());
        rewrite_exchange(&mut input, &mut output, &mut relay).unwrap();
        peer.join().unwrap();
        output.set_position(0);
        for (index, kind) in replies.iter().enumerate() {
            let bytes = editor_protocol::read_frame(&mut output).unwrap();
            let observed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(observed, serde_json::json!({"type":kind, "step":index}));
        }
        assert_eq!(output.position() as usize, output.get_ref().len());
    }

    #[test]
    fn actual_relay_refuses_an_early_offer_or_a_third_guard() {
        let sent = [
            "rewrite",
            "selection",
            "armed",
            "current",
            "current",
            "current",
        ];
        let replies = [
            "selectionRequest",
            "arm",
            "resume",
            "verify",
            "verify",
            "offer",
        ];
        for (bad_step, unexpected) in [(3, "offer"), (5, "verify")] {
            let mut input = Cursor::new(Vec::new());
            for kind in sent {
                editor_protocol::write(&mut input, &serde_json::json!({"type":kind})).unwrap();
            }
            input.set_position(0);
            let (mut relay, mut broker) = UnixStream::pair().unwrap();
            let peer = std::thread::spawn(move || {
                for (index, reply) in replies.iter().enumerate().take(bad_step + 1) {
                    editor_protocol::read_frame(&mut broker).unwrap();
                    editor_protocol::write(
                        &mut broker,
                        &serde_json::json!({
                            "type": if index == bad_step {unexpected} else {reply}
                        }),
                    )
                    .unwrap();
                }
            });
            let mut output = Cursor::new(Vec::new());
            assert_eq!(
                rewrite_exchange(&mut input, &mut output, &mut relay),
                Err(())
            );
            peer.join().unwrap();
            output.set_position(0);
            for kind in replies.iter().take(bad_step) {
                let bytes = editor_protocol::read_frame(&mut output).unwrap();
                let observed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(observed["type"], *kind);
            }
            assert_eq!(
                output.position() as usize,
                output.get_ref().len(),
                "out-of-order frame was not forwarded"
            );
        }
    }
}
fn main() {
    #[cfg(target_os = "macos")]
    let ok = if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--editor")) {
        editor_relay(None).is_ok()
    } else if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--nova-editor")) {
        editor_relay(Some("nova")).is_ok()
    } else if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--macvim-editor"))
    {
        editor_relay(Some("macvim")).is_ok()
    } else if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--editor-watch"))
    {
        editor_watch(false).is_ok()
    } else if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--macvim-watch"))
    {
        editor_watch(true).is_ok()
    } else if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--nova-rewrite"))
    {
        editor_rewrite("nova").is_ok()
    } else if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--macvim-rewrite"))
    {
        editor_rewrite("macvim").is_ok()
    } else {
        relay().is_ok()
    };
    #[cfg(not(target_os = "macos"))]
    let ok = false;
    if !ok {
        std::process::exit(1);
    }
}
