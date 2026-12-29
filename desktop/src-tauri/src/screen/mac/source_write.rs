//! Source-only generation uses instructions alone. Selected-source rewrite is a separate request
//! taking only an explicitly confirmed, bounded excerpt cleared by local redaction.
use super::{hand::Writing, runtime, service_call};
use crate::screen::{
    privacy::detect::find_sensitive,
    protocol::{LineSplitter, TRANSCRIPT_CHARS},
    secret::SecretBytes,
    write_protocol::WriteKind,
};
use serde::Serialize;
use std::sync::OnceLock;
use tauri::AppHandle;

pub(crate) const MAX_EXCERPT_UNITS: u32 = 2000;
pub(crate) const REWRITE_REQUEST: &str = "Rewrite the selected text for clarity and correctness.";
const REFUSED: &str = "This selected text is unavailable or contains protected content. Choose a smaller selection without private details.";

pub(super) enum SelectedRequest<'a> {
    Literal(&'a str),
    Rewrite(&'a str),
}

/// Only these locally recognized commands grant a new source operation. Model intent never can.
pub(super) fn selected_request(words: &str) -> Option<SelectedRequest<'_>> {
    fn after<'a>(words: &'a str, command: &str) -> Option<&'a str> {
        let (prefix, rest) = words.split_at_checked(command.len())?;
        if !prefix.eq_ignore_ascii_case(command) {
            return None;
        }
        if rest.is_empty() || rest == "." {
            return Some("");
        }
        if let Some(rest) = rest.strip_prefix([':', ',']) {
            Some(rest.strip_prefix(' ').unwrap_or(rest))
        } else {
            rest.strip_prefix(' ')
        }
    }
    if let Some(text) = after(words.trim_start(), "replace selection with") {
        return Some(SelectedRequest::Literal(text));
    }
    after(words.trim(), "rewrite selected text").map(|extra| {
        SelectedRequest::Rewrite(if extra.trim().is_empty() {
            REWRITE_REQUEST
        } else {
            extra.trim()
        })
    })
}

pub(crate) fn valid_excerpt(text: &str, units: u32) -> bool {
    (1..=MAX_EXCERPT_UNITS).contains(&units)
        && text.encode_utf16().count() == units as usize
        && visible_source(text)
}

fn valid_replacement(text: &str) -> bool {
    text.encode_utf16().count() <= crate::screen::write_protocol::TEXT_CHARS && visible_source(text)
}

fn visible_source(text: &str) -> bool {
    static UNSAFE_DISPLAY: OnceLock<regex::Regex> = OnceLock::new();
    !text.trim().is_empty()
        && !UNSAFE_DISPLAY
            .get_or_init(|| {
                regex::Regex::new(r"[\p{Cc}\p{Cf}&&[^\n\t]]")
                    .expect("valid excerpt display pattern")
            })
            .is_match(text)
}

pub(crate) fn reviewed_excerpt(app: &AppHandle, text: &str, units: u32) -> Result<(), String> {
    let (config, reset) = runtime::of(app)?.snapshot();
    if reset
        || !valid_excerpt(text, units)
        || contains_protected_details(text, config.privacy.redaction)
    {
        return Err(REFUSED.into());
    }
    Ok(())
}
fn contains_protected_details(
    text: &str,
    mut rules: crate::screen::privacy::detect::RedactionRules,
) -> bool {
    // Credential protection is mandatory for this new upload, even with permissive image settings.
    rules.emails = true;
    rules.cards = true;
    rules.secrets = true;
    rules.codes = true;
    !find_sensitive(text, &rules).is_empty()
        || text
            .lines()
            .any(|line| !find_sensitive(line, &rules).is_empty())
        || provider_protected_details(text)
}

// The shared provider redactor is still authoritative on the exact rendered request. Mirror
// its additional high-precision forms here so they are refused before the excerpt leaves Mac.
fn provider_protected_details(text: &str) -> bool {
    static PATTERNS: OnceLock<Vec<regex::Regex>> = OnceLock::new();
    PATTERNS
        .get_or_init(|| {
            let patterns = [
                r#"(?i)https?://[^\s"'<>]*[?&](?:token|access_token|refresh_token|id_token|api_key|apikey|sig|signature|sessionid|password|client_secret)=[^&#\s]*"#,
                r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}",
                r"\b(?:sk|rk)-(?:live|test|proj|ant)?[A-Za-z0-9_-]{20,}",
                r"\bxox[abposr]-[A-Za-z0-9-]{10,}",
                r"\b(?:sb_secret_|mewdt_)[A-Za-z0-9_-]{16,}",
                r"(?i)\b(?:password|passwd|pwd|passcode)\b\s*[:=]\s*\S+",
            ];
            patterns
                .into_iter()
                .map(|pattern| regex::Regex::new(pattern).expect("valid provider protection pattern"))
                .collect()
        })
        .iter()
        .any(|pattern| pattern.is_match(text))
}

pub(super) fn generate(
    app: &AppHandle,
    account: &[u8; 32],
    request: &str,
    producer: &str,
    current: &dyn Fn() -> bool,
) -> Result<String, String> {
    generate_impl(app, account, request, producer, None, current, current)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn rewrite(
    app: &AppHandle,
    account: &[u8; 32],
    request: &str,
    producer: &str,
    excerpt: &str,
    units: u32,
    current: &dyn Fn() -> bool,
    before_send: &dyn Fn() -> bool,
) -> Result<String, String> {
    reviewed_excerpt(app, excerpt, units)?;
    generate_impl(
        app,
        account,
        request,
        producer,
        Some(excerpt),
        current,
        before_send,
    )
}

#[allow(clippy::too_many_arguments)]
fn generate_impl(
    app: &AppHandle,
    account: &[u8; 32],
    request: &str,
    producer: &str,
    selection: Option<&str>,
    current: &dyn Fn() -> bool,
    before_send: &dyn Fn() -> bool,
) -> Result<String, String> {
    if !current()
        || !super::source_access::supported(producer)
        || request.trim().is_empty()
        || request.encode_utf16().count() > TRANSCRIPT_CHARS
    {
        return Err("Source writing is no longer authorized.".into());
    }
    let label = match producer {
        "app.cyan.markedit" => "markedit.exe",
        "com.panic.Nova" => "nova.exe",
        "org.vim.MacVim" => "macvim.exe",
        _ => return Err("Unsupported source producer.".into()),
    };
    #[derive(Serialize)]
    struct Request<'a> {
        transcript: &'a str,
        app: &'static str,
        scope: &'static str,
        context: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        selection: Option<&'a str>,
    }
    let body = SecretBytes::from_vec(
        serde_json::to_vec(&Request {
            transcript: request,
            app: label,
            scope: "window",
            context: if selection.is_some() {
                "selected_source"
            } else {
                "source_only"
            },
            selection,
        })
        .map_err(|_| "Couldn't prepare source writing.")?,
    );
    let mut lines = LineSplitter::default();
    let mut writing = Writing::default();
    let reply = service_call::post_source_bound(
        app,
        body.as_slice(),
        account,
        &|| !current(),
        before_send,
        |chunk| {
            if current() {
                for line in lines.push(chunk) {
                    writing.feed(&line);
                }
            }
        },
    );
    if !current() {
        return Err("Source writing was cancelled.".into());
    }
    reply.map_err(|e| e.to_string())?;
    if let Some(line) = lines.finish() {
        writing.feed(&line);
    }
    let text = writing.take_prepared_kind(if selection.is_some() {
        WriteKind::Replace
    } else {
        WriteKind::Insert
    })?;
    if selection.is_some() && !valid_replacement(&text) {
        return Err(REFUSED.into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::privacy::detect::RedactionRules;

    #[test]
    fn only_explicit_local_commands_select_the_new_source_paths() {
        assert!(matches!(
            selected_request("Replace selection with Exact 😀."),
            Some(SelectedRequest::Literal("Exact 😀."))
        ));
        assert!(matches!(
            selected_request("Rewrite selected text: Make it shorter."),
            Some(SelectedRequest::Rewrite("Make it shorter."))
        ));
        assert!(matches!(
            selected_request("Rewrite selected text."),
            Some(SelectedRequest::Rewrite(REWRITE_REQUEST))
        ));
        for indirect in [
            "Please rewrite this",
            "Rewrite selected textbook",
            "Can I replace selection with a word?",
        ] {
            assert!(selected_request(indirect).is_none());
        }
    }

    #[test]
    fn excerpt_accepts_only_the_exact_bounded_visible_text() {
        assert!(valid_excerpt("a\t😀\nb", 6));
        assert!(!valid_excerpt("a\t😀\nb", 5));
        assert!(!valid_excerpt("a\u{202e}b", 3));
        assert!(!valid_excerpt("\t\n", 2));
        assert!(!valid_excerpt(&"a".repeat(2001), 2001));
    }

    #[test]
    fn replacement_uses_visible_unicode_policy_and_its_separate_utf16_limit() {
        assert!(valid_replacement("  visible\t😀\ntext  "));
        assert!(valid_replacement(&"😀".repeat(6000)));
        for text in [
            " \t\n",
            "safe\u{202e}hidden",
            "safe\u{200d}hidden",
            "safe\u{0085}hidden",
            &"😀".repeat(6001),
        ] {
            assert!(!valid_replacement(text));
        }
    }

    #[test]
    fn local_screen_redaction_refuses_protected_text_even_with_permissive_image_settings() {
        let rules = RedactionRules {
            cards: false,
            secrets: false,
            codes: false,
            emails: false,
            phones: false,
        };
        assert!(contains_protected_details(
            "token = fixture_value_12345",
            rules
        ));
        assert!(contains_protected_details(
            "Verification code\n123456",
            rules
        ));
        assert!(contains_protected_details("4111 1111 1111 1111", rules));
        for text in [
            "fixture@example.com",
            "https://example.test/object?sig=fixture",
            "https://example.test/object?a=public&client_secret=x",
            "mewdt_abcdefghijklmnop",
            "sb_secret_abcdefghijklmnop",
            "rk-abcdefghijklmnopqrst",
            "xoxo-abcdefghijklmnop",
            "eyJabcdefgh.abcdefghijk.abcdefghijk",
            "passwd: x",
            "passcode=ok",
        ] {
            assert!(
                contains_protected_details(text, rules),
                "provider-protected form missed"
            );
        }
        assert!(!contains_protected_details(
            "A student plans a geologic survey.",
            rules
        ));
    }
}
