//! The CSP allows our native image schemes. Each handler independently requires its exact
//! local URI shape before checking the owning webview, live draft and nonce-bound image path.
use tauri::http::{Method, Uri};

pub(crate) fn allowed(method: &Method, uri: &Uri, scheme: &str) -> bool {
    let query = match scheme {
        "mewclip" => uri.query().is_none(),
        // The bundled Handoff page refreshes a changed crop with `?v=${Date.now()}`.
        "mewhandoff" => uri.query().is_none_or(|query| {
            query.strip_prefix("v=").is_some_and(|value| {
                !value.is_empty()
                    && value.len() <= 16
                    && value.bytes().all(|byte| byte.is_ascii_digit())
            })
        }),
        _ => false,
    };
    method == Method::GET
        && uri.scheme_str() == Some(scheme)
        && uri
            .authority()
            .is_some_and(|host| host.as_str() == "localhost")
        && !uri.path().contains('#')
        && query
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_preview_requests_require_the_exact_local_scheme_host_and_get() {
        for scheme in ["mewclip", "mewhandoff"] {
            let uri: Uri = format!("{scheme}://localhost/nonce/frame.jpg")
                .parse()
                .unwrap();
            assert!(allowed(&Method::GET, &uri, scheme));
            for method in [Method::POST, Method::HEAD, Method::PUT, Method::DELETE] {
                assert!(!allowed(&method, &uri, scheme));
            }
            for other in [
                format!("{scheme}://untrusted.invalid/nonce/frame.jpg"),
                format!("{scheme}://localhost.untrusted.invalid/nonce/frame.jpg"),
                format!("{scheme}://localhost:123/nonce/frame.jpg"),
                format!("{scheme}://user@localhost/nonce/frame.jpg"),
                "https://localhost/nonce/frame.jpg".into(),
                "/nonce/frame.jpg".into(),
            ] {
                let uri = other.parse().unwrap();
                assert!(!allowed(&Method::GET, &uri, scheme), "{other}");
            }
            assert!(!allowed(&Method::GET, &uri, "untrusted"));
        }
    }

    #[test]
    fn only_handoff_accepts_its_bounded_decimal_cache_buster() {
        for (query, permitted) in [
            ("v=0", true),
            ("v=1797552000000", true),
            ("v=9999999999999999", true),
            ("v=99999999999999999", false),
            ("v=", false),
            ("v=-1", false),
            ("v=1.2", false),
            ("v=%31", false),
            ("v=1&v=2", false),
            ("v=1&extra=2", false),
            ("extra=1", false),
        ] {
            for scheme in ["mewclip", "mewhandoff"] {
                let uri = format!("{scheme}://localhost/nonce/frame.jpg?{query}")
                    .parse()
                    .unwrap();
                assert_eq!(
                    allowed(&Method::GET, &uri, scheme),
                    scheme == "mewhandoff" && permitted,
                    "{scheme}: {query}"
                );
            }
        }
    }

    #[test]
    fn fragments_do_not_change_the_native_request_identity() {
        for scheme in ["mewclip", "mewhandoff"] {
            let query = if scheme == "mewhandoff" { "?v=123" } else { "" };
            let canonical: Uri = format!("{scheme}://localhost/nonce/frame.jpg{query}")
                .parse()
                .unwrap();
            // URL fragments never reach an HTTP request: http::Uri removes them while
            // parsing. Authorization must still check the retained scheme/host/query.
            let with_fragment: Uri = format!("{canonical}#fragment").parse().unwrap();
            assert_eq!(with_fragment, canonical);
            assert!(allowed(&Method::GET, &with_fragment, scheme));
            let foreign: Uri =
                format!("{scheme}://untrusted.invalid/nonce/frame.jpg#localhost/nonce/frame.jpg")
                    .parse()
                    .unwrap();
            assert!(!allowed(&Method::GET, &foreign, scheme));
        }
    }
}
