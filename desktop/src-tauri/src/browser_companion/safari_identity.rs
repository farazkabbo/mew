//! Stable OS-profile and JavaScript-profile namespacing for Safari pairing.
use crate::browser_companion_protocol as wire;
use sha2::{Digest, Sha256};

pub(super) fn profile_id(os_profile: &str, javascript_profile: &str) -> Option<String> {
    if !wire::is_safari_profile(os_profile) || !wire::is_id(javascript_profile) {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(b"neb-safari-profile-v1\n");
    hash.update(os_profile.as_bytes());
    hash.update(b"\n");
    hash.update(javascript_profile.as_bytes());
    Some(format!("{:x}", hash.finalize())[..32].to_owned())
}

pub(super) fn origin(os_profile: &str) -> Option<String> {
    wire::is_safari_profile(os_profile)
        .then(|| format!("safari-extension://app.mew.desktop.safari/{os_profile}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const JS: &str = "11111111111111111111111111111111";
    #[test]
    fn profiles_match_cross_language_golden_hashes_and_reconnect_stably() {
        for (os, js, expected) in [
            ("default", JS, "bafa3b4cb747550d177054f3ba3eea3c"),
            (
                "00000000-0000-0000-0000-000000000000",
                JS,
                "e66925ee729112f194b964dbe733934e",
            ),
            (
                "12345678-abcd-0000-0000-123456789abc",
                "22222222222222222222222222222222",
                "40db59fe88214fc31bd2606182dcbf16",
            ),
        ] {
            assert_eq!(profile_id(os, js).as_deref(), Some(expected));
            assert_eq!(profile_id(os, js), profile_id(os, js));
            assert_eq!(
                origin(os),
                Some(format!("safari-extension://app.mew.desktop.safari/{os}"))
            );
        }
        assert_ne!(
            profile_id("default", JS),
            profile_id("default", "22222222222222222222222222222222")
        );
        assert_ne!(
            profile_id("default", JS),
            profile_id("00000000-0000-0000-0000-000000000000", JS)
        );
    }
    #[test]
    fn malformed_os_and_javascript_profiles_never_create_pairing_identities() {
        for os in [
            "",
            "DEFAULT",
            " default",
            "default/other",
            "00000000-0000-0000-0000-00000000000G",
            "00000000000000000000000000000000",
            "é0000000-0000-0000-0000-000000000000",
        ] {
            assert_eq!(profile_id(os, JS), None);
            assert_eq!(origin(os), None);
        }
        for js in [
            "",
            "short",
            "1111111111111111111111111111111A",
            "11111111111111111111111111111111\n",
        ] {
            assert_eq!(profile_id("default", js), None);
        }
    }
}
