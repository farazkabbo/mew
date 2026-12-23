//! Separate executable: native tests never overwrite or launch the ordinary desktop binary.
fn main() {
    mew_desktop_lib::run();
}
