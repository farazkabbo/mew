//! Text-first prompting (master plan WS-5, L2; behind `LOCAL_HYBRID`, off): when the words on
//! screen (Windows OCR, on this computer, after redaction) are enough to answer, send those
//! words instead of the picture. A picture costs ~560–1120 input tokens and carries everything
//! on screen; the words carry only what was read, and only after the privacy pipeline.
//!
//! Pure: `choose` decides from what OCR read and what was asked. The picture is still sent
//! whenever the question is about how something looks (a chart, a diagram, a colour, a layout,
//! "where"), when OCR read too little or wasn't sure, or when the circled area is mostly not text.

/// What OCR read, for the decision (counts and confidence only, no text needed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Read {
    pub words: usize,
    /// Mean confidence, 0–1 (Windows OCR gives none per word: 1.0 when it read lines cleanly).
    pub confidence: f32,
    /// Share of the circled area covered by recognised lines, 0–1.
    pub text_cover: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Send {
    /// The words only.
    Text,
    /// The picture (with the words beside it when there are some).
    Picture,
}

pub const MIN_WORDS: usize = 6;
pub const MIN_CONFIDENCE: f32 = 0.8;
pub const MIN_COVER: f32 = 0.35;

/// Words in a question that ask about how something looks.
const VISUAL: &[&str] = &[
    "chart",
    "graph",
    "plot",
    "diagram",
    "picture",
    "image",
    "photo",
    "drawing",
    "draw",
    "colour",
    "color",
    "shape",
    "look",
    "looks",
    "layout",
    "where",
    "arrow",
    "icon",
    "map",
    "figure",
    "table",
    "curve",
    "axis",
    "logo",
    "screenshot",
    "font",
];

/// Whether to send the words or the picture.
pub fn choose(read: Read, question: &str) -> Send {
    let q = question.to_lowercase();
    let visual = q
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| VISUAL.contains(&w));
    if visual
        || read.words < MIN_WORDS
        || read.confidence < MIN_CONFIDENCE
        || read.text_cover < MIN_COVER
    {
        Send::Picture
    } else {
        Send::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAGRAPH: Read = Read {
        words: 80,
        confidence: 0.95,
        text_cover: 0.8,
    };

    #[test]
    fn a_paragraph_question_goes_as_words() {
        assert_eq!(
            choose(PARAGRAPH, "what does this sentence mean?"),
            Send::Text
        );
        assert_eq!(choose(PARAGRAPH, "translate this into Bengali"), Send::Text);
    }

    #[test]
    fn anything_about_how_it_looks_goes_as_a_picture() {
        for q in [
            "why does the chart dip here?",
            "where is the Export button?",
            "what colour is it",
        ] {
            assert_eq!(choose(PARAGRAPH, q), Send::Picture, "{q}");
        }
    }

    #[test]
    fn too_little_or_unsure_text_goes_as_a_picture() {
        let few = Read {
            words: 3,
            ..PARAGRAPH
        };
        let unsure = Read {
            confidence: 0.5,
            ..PARAGRAPH
        };
        let sparse = Read {
            text_cover: 0.1,
            ..PARAGRAPH
        };
        for read in [few, unsure, sparse] {
            assert_eq!(choose(read, "explain this"), Send::Picture);
        }
    }
}
