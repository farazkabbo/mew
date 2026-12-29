//! A stale renderer action must never consume a replacement native preview.
pub(crate) fn take_matching<T>(
    slot: &mut Option<T>,
    expected: &str,
    nonce: impl FnOnce(&T) -> &str,
) -> Option<T> {
    if expected.is_empty()
        || expected.len() > 128
        || slot.as_ref().is_none_or(|draft| nonce(draft) != expected)
    {
        return None;
    }
    slot.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obsolete_save_and_cancel_leave_the_replacement_pixels_owned_by_its_preview() {
        struct Draft {
            nonce: &'static str,
            pixels: Vec<u8>,
        }
        let mut slot = Some(Draft {
            nonce: "preview-b",
            pixels: vec![2; 16],
        });
        for stale_action in ["preview-a", "", &"a".repeat(129)] {
            assert!(take_matching(&mut slot, stale_action, |d| d.nonce).is_none());
            assert_eq!(slot.as_ref().unwrap().pixels, vec![2; 16]);
        }
        let saved = take_matching(&mut slot, "preview-b", |d| d.nonce).unwrap();
        assert_eq!(saved.pixels, vec![2; 16]);
        assert!(take_matching(&mut slot, "preview-b", |d| d.nonce).is_none());
    }
}
