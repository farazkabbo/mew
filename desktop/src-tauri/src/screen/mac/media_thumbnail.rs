//! Independently bounds a browser-provided JPEG thumbnail before WebKit receives it.
//! The browser already re-encodes artwork, but wire metadata never substitutes for validation.
use crate::screen::base64;
const PREFIX: &str = "data:image/jpeg;base64,";
const MAX_DATA_URL: usize = 10_000;
pub(super) fn valid(value: &str) -> bool {
    if value.len() > MAX_DATA_URL {
        return false;
    }
    let Some(encoded) = value.strip_prefix(PREFIX) else {
        return false;
    };
    if encoded.is_empty()
        || !encoded
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
    {
        return false;
    }
    let Some(bytes) = base64::decode(encoded) else {
        return false;
    };
    if bytes.len() > 7_000 || !bytes.starts_with(&[255, 216]) || !bytes.ends_with(&[255, 217]) {
        return false;
    }
    let Some((width, height)) = extent(&bytes) else {
        return false;
    };
    (1..=128).contains(&width) && (1..=128).contains(&height)
}
fn extent(bytes: &[u8]) -> Option<(u16, u16)> {
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 255 {
            return None;
        }
        at += 1;
        while at < bytes.len() && bytes[at] == 255 {
            at += 1;
        }
        let marker = *bytes.get(at)?;
        at += 1;
        if matches!(marker, 0xda | 0xd9) {
            return None;
        }
        if marker == 1 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        let length = u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize;
        if length < 2 || at.checked_add(length)? > bytes.len() {
            return None;
        }
        if matches!(marker, 0xc0..=0xc2) {
            if length < 8 || bytes[at + 2] != 8 {
                return None;
            }
            return Some((
                u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]),
                u16::from_be_bytes([bytes[at + 3], bytes[at + 4]]),
            ));
        }
        at += length;
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(width: u16, height: u16) -> String {
        let mut bytes = vec![255, 216, 255, 192, 0, 11, 8];
        bytes.extend(height.to_be_bytes());
        bytes.extend(width.to_be_bytes());
        bytes.extend([1, 1, 17, 0, 255, 217]);
        format!("{PREFIX}{}", base64::encode(&bytes))
    }
    #[test]
    fn only_small_bounded_jpeg_headers_reach_the_island() {
        assert!(valid(&fixture(64, 64)));
        assert!(!valid(&fixture(0, 64)));
        assert!(!valid(&fixture(64, 129)));
        assert!(!valid(&fixture(4000, 4000)));
        for value in [
            "https://example.com/art.jpg",
            "data:image/svg+xml;base64,abc",
            "data:image/jpeg;base64,@@@@",
            "data:image/jpeg;base64,/9j/",
        ] {
            assert!(!valid(value));
        }
        assert!(!valid(&format!("{PREFIX}{}", "a".repeat(10_000))));
    }
    #[test]
    fn truncated_and_oversized_segments_do_not_become_dimensions() {
        for bytes in [
            vec![255, 216, 255, 192, 0, 1, 8, 0, 64, 0, 64, 255, 217],
            vec![255, 216, 255, 192, 255, 255, 8, 0, 64, 0, 64, 255, 217],
        ] {
            assert!(!valid(&format!("{PREFIX}{}", base64::encode(&bytes))));
        }
    }
}
