// No console window behind the app in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--configure-local-media") {
        let exact =
            std::env::args().skip(1).collect::<Vec<_>>() == ["--configure-local-media", "roon"];
        if !exact || mew_desktop_lib::configure_local_media().is_err() {
            eprintln!("Local media setup refused. Follow the media companion setup guide.");
            std::process::exit(1);
        }
        return;
    }
    mew_desktop_lib::run();
}
