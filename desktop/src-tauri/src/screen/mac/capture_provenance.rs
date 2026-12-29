//! Optional metadata sampled around each actual authorized window acquisition.
//! Missing metadata never grants pixels or rejects an otherwise valid image.
use super::{
    capture,
    media::PlaybackSnapshot,
    pipeline::{self, Monitor, Service, Target},
};
use crate::screen::{image::Pixels, privacy::redact::OcrLine, secret::SecretBytes};

pub(super) struct SourceMetadata {
    pub target: Target,
    pub captured_at: std::time::SystemTime,
    pub playback: Option<PlaybackSnapshot>,
    pub title: Option<SecretBytes>,
}

/// Keep the exact source, but omit uncertain clocks. Equal whole seconds across acquisition
/// avoid pretending DOM samples have frame-exact synchronization or borrowing another clock.
pub(super) fn stable_playback(
    before: Option<PlaybackSnapshot>,
    after: Option<PlaybackSnapshot>,
) -> Option<PlaybackSnapshot> {
    let (mut before, after) = (before?, after?);
    if !before.same_source(&after) {
        return None;
    }
    if before.position_sec != after.position_sec || before.playing != after.playing {
        before.position_sec = None;
    }
    Some(before)
}

pub(super) fn stable_title(
    before: Option<SecretBytes>,
    after: Option<SecretBytes>,
) -> Option<SecretBytes> {
    let (before, after) = (before?, after?);
    (before.as_slice() == after.as_slice()).then_some(before)
}

pub(super) type Acquire<'a> =
    dyn FnMut(&Target, &mut dyn FnMut() -> bool) -> Result<Pixels, capture::Error> + 'a;
pub(super) struct ObservedService<'a> {
    pub acquire: &'a mut Acquire<'a>,
}
impl Service for ObservedService<'_> {
    fn capture(
        &mut self,
        target: &Target,
        monitor: Option<&Monitor>,
        guard: &mut dyn FnMut(&Target) -> bool,
    ) -> Result<Pixels, capture::Error> {
        pipeline::capture_with(target, monitor, guard, &mut self.acquire)
    }
    fn recognize(&mut self, pixels: &Pixels) -> Result<Vec<OcrLine>, capture::Error> {
        pipeline::NativeService.recognize(pixels)
    }
    fn encode(&mut self, pixels: &Pixels) -> Result<SecretBytes, capture::Error> {
        pipeline::NativeService.encode(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::super::media::PlaybackBinding;
    use super::*;
    fn sample(position: u32) -> PlaybackSnapshot {
        PlaybackSnapshot {
            playing: false,
            position_sec: Some(position),
            source_url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
            binding: Some(PlaybackBinding {
                connection: "profile-a".into(),
                window: 1,
                tab: 2,
                document: "document-a".into(),
                media: "player-a".into(),
            }),
        }
    }
    #[test]
    fn per_source_clocks_require_same_player_and_stable_acquisition_samples() {
        let first = sample(42);
        assert_eq!(
            stable_playback(Some(first.clone()), Some(first.clone()))
                .unwrap()
                .position_sec,
            Some(42)
        );
        assert_eq!(
            stable_playback(Some(first.clone()), Some(sample(43)))
                .unwrap()
                .position_sec,
            None
        );
        assert_eq!(
            stable_playback(Some(first.clone()), Some(sample(3)))
                .unwrap()
                .position_sec,
            None
        );
        let mut playing = first.clone();
        playing.playing = true;
        assert_eq!(
            stable_playback(Some(first.clone()), Some(playing))
                .unwrap()
                .position_sec,
            None
        );
        for field in 0..6 {
            let mut other = first.clone();
            let binding = other.binding.as_mut().unwrap();
            match field {
                0 => binding.connection = "profile-b".into(),
                1 => binding.window += 1,
                2 => binding.tab += 1,
                3 => binding.document = "document-b".into(),
                4 => binding.media = "player-b".into(),
                _ => other.source_url = "https://example.com/other".into(),
            }
            assert!(stable_playback(Some(first.clone()), Some(other)).is_none());
        }
        assert!(stable_playback(Some(first), None).is_none());
    }
    #[test]
    fn native_titles_cannot_be_retargeted_after_pixels() {
        let title = || Some(SecretBytes::from_vec(b"Captured document".to_vec()));
        assert!(stable_title(title(), title()).is_some());
        assert!(stable_title(
            title(),
            Some(SecretBytes::from_vec(b"Replacement document".to_vec()))
        )
        .is_none());
        assert!(stable_title(title(), None).is_none());
    }
}
