//! Public AppKit metadata and a native-only consent dialog. Never reads windows or AX content.
use super::{Candidate, ProcessIdentity};
use objc2::{class, msg_send, runtime::AnyObject};
use objc2_foundation::NSString;
use std::ffi::{c_char, CStr};
unsafe extern "C" {
    fn pthread_main_np() -> i32;
}
pub(super) fn main_thread() -> bool {
    unsafe { pthread_main_np() != 0 }
}
unsafe fn string(object: *mut AnyObject, limit: usize) -> Option<String> {
    if object.is_null() {
        return None;
    }
    let bytes: *const c_char = unsafe { msg_send![object, UTF8String] };
    if bytes.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(bytes) }.to_str().ok()?;
    (!text.is_empty() && text.len() <= limit && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}
pub(super) fn metadata(pid: i32) -> Option<(ProcessIdentity, String)> {
    if !main_thread() {
        return None;
    }
    objc2::rc::autoreleasepool(|_| unsafe {
        let app: *mut AnyObject =
            msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        if app.is_null() {
            return None;
        }
        let regular: isize = msg_send![app, activationPolicy];
        let terminated: bool = msg_send![app, isTerminated];
        if regular != 0 || terminated {
            return None;
        }
        let identity = super::super::privacy::process_identity(pid)?;
        let name: *mut AnyObject = msg_send![app, localizedName];
        Some((identity, string(name, 256)?))
    })
}
pub(super) fn list() -> Vec<Candidate> {
    if !main_thread() {
        return vec![];
    }
    objc2::rc::autoreleasepool(|_| unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        if workspace.is_null() {
            return vec![];
        }
        let apps: *mut AnyObject = msg_send![workspace, runningApplications];
        if apps.is_null() {
            return vec![];
        }
        let count: usize = msg_send![apps, count];
        if count > 1024 {
            return vec![];
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        let mut result = vec![];
        for index in 0..count {
            if std::time::Instant::now() >= deadline {
                break;
            }
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: index];
            if app.is_null() {
                continue;
            }
            let pid: i32 = msg_send![app, processIdentifier];
            if let Some((identity, name)) = metadata(pid) {
                if let Some(peer) = super::verified(&identity) {
                    if std::time::Instant::now() >= deadline {
                        break;
                    }
                    result.push(Candidate {
                        pid,
                        launch: identity.launch_time_bits.to_string(),
                        bundle_id: identity.bundle_id,
                        code_hash: peer.code_hash().into(),
                        name,
                        publisher: peer.publisher().into(),
                        control_supported: super::control_supported(peer.identifier()),
                    });
                }
            }
        }
        result.sort_by(|a, b| a.name.cmp(&b.name).then(a.pid.cmp(&b.pid)));
        result.truncate(128);
        result
    })
}
/// Cancel is first/default and Escape also cancels. Approve has no keyboard equivalent.
pub(super) fn consent(candidate: &Candidate, control: bool) -> bool {
    if !main_thread() {
        return false;
    }
    objc2::rc::autoreleasepool(|_| unsafe {
        let alert: *mut AnyObject = msg_send![class!(NSAlert), new];
        if alert.is_null() {
            return false;
        }
        let title = NSString::from_str("Allow this native app in Screen Coach?");
        let scope = if control {
            "read its ordinary native windows and control supported native fields"
        } else {
            "read its ordinary native windows"
        };
        let detail = NSString::from_str(&format!("{}\nPublisher: {}\nIdentifier: {}\n\nAllow Neb to {} when you use Screen Coach. Secure fields and web content stay excluded. App updates require approval again. You can remove this approval in Settings.", candidate.name, candidate.publisher, candidate.bundle_id, scope));
        let _: () = msg_send![alert, setMessageText: &*title];
        let _: () = msg_send![alert, setInformativeText: &*detail];
        let cancel: *mut AnyObject =
            msg_send![alert, addButtonWithTitle: &*NSString::from_str("Cancel")];
        let approve: *mut AnyObject =
            msg_send![alert, addButtonWithTitle: &*NSString::from_str("Allow App")];
        let _: () = msg_send![cancel, setKeyEquivalent: &*NSString::from_str("\r")];
        let _: () = msg_send![approve, setKeyEquivalent: &*NSString::from_str("")];
        let window: *mut AnyObject = msg_send![alert, window];
        let cancel_cell: *mut AnyObject = msg_send![cancel, cell];
        let _: () = msg_send![window, setDefaultButtonCell: cancel_cell];
        let response: isize = msg_send![alert, runModal];
        let _: () = msg_send![alert, release];
        response == 1001
    })
}
