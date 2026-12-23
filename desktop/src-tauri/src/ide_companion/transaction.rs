//! One exchange after OS peer authentication and native-owned pending-slot consumption.
use super::protocol::{self as wire, Context, Incoming};
use std::{
    io::{self, Read, Write},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Applied,
    Refused,
    Unknown,
}
impl Outcome {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Refused => "refused",
            Self::Unknown => "unknown",
        }
    }
}
fn echo(kind: &str, request: &str, c: &Context) -> serde_json::Value {
    serde_json::json!({"type":kind,"version":1,"request":request,"session":c.session,"document":c.document,"revision":c.revision,"start":c.start,"end":c.end,"length":c.length})
}
pub(super) fn exchange(
    io: &mut (impl Read + Write),
    context: &Context,
    text: &str,
    deadline: Instant,
    mut current: impl FnMut() -> bool,
) -> io::Result<Outcome> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| wire::invalid())?;
    let request = uuid::Builder::from_random_bytes(random)
        .into_uuid()
        .to_string();
    let remaining = deadline.saturating_duration_since(Instant::now());
    let expiry = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| wire::invalid())?
        .as_millis()
        + remaining.as_millis();
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Offer<'a> {
        r#type: &'static str,
        version: u32,
        request: &'a str,
        session: &'a str,
        document: &'a str,
        revision: &'a str,
        start: u32,
        end: u32,
        length: u32,
        text: &'a str,
        expires_at_unix_ms: u64,
    }
    // Deliberately validated just before disclosure, as well as before mutation dispatch.
    if !context.valid() || !wire::valid_text(text) || !current() || Instant::now() >= deadline {
        return Err(wire::invalid());
    }
    wire::write(
        io,
        &Offer {
            r#type: "offer",
            version: 1,
            request: &request,
            session: &context.session,
            document: &context.document,
            revision: &context.revision,
            start: context.start,
            end: context.end,
            length: context.length,
            text,
            expires_at_unix_ms: expiry as u64,
        },
    )?;
    let Incoming::Ready {
        version,
        request: r,
        session,
        document,
        revision,
        start,
        end,
        length,
    } = wire::read(io)?
    else {
        return Err(wire::invalid());
    };
    if version != 1
        || r != request
        || context
            != &(Context {
                session,
                document,
                revision,
                start,
                end,
                length,
            })
        || !current()
        || Instant::now() >= deadline
    {
        wire::write(
            io,
            &serde_json::json!({"type":"reject","version":1,"code":"changed"}),
        )?;
        return Err(wire::invalid());
    }
    let mut commit = echo("commit", &request, context);
    commit["expiresAtUnixMs"] = serde_json::json!(expiry as u64);
    wire::write(io, &commit)?;
    // The dispatch is single-use. An absent or invalid ACK is uncertainty, never a retry.
    match wire::read(io) {
        Ok(Incoming::Result {
            version: 1,
            request: r,
            session,
            document,
            status,
        }) if r == request && session == context.session && document == context.document => {
            match status.as_str() {
                "applied" => Ok(Outcome::Applied),
                "refused" => Ok(Outcome::Refused),
                _ => Ok(Outcome::Unknown),
            }
        }
        _ => Ok(Outcome::Unknown),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, io::Cursor, time::Duration};
    struct Fixture<'a> {
        input: Cursor<Vec<u8>>,
        pending: Vec<u8>,
        sent: Vec<String>,
        failure: &'a str,
        live: &'a Cell<bool>,
    }
    impl Read for Fixture<'_> {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.input.read(b)
        }
    }
    impl Write for Fixture<'_> {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.pending.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            let n = u32::from_le_bytes(self.pending[..4].try_into().unwrap()) as usize;
            let mut value: serde_json::Value =
                serde_json::from_slice(&self.pending[4..4 + n]).unwrap();
            self.pending.clear();
            let kind = value["type"].as_str().unwrap().to_owned();
            self.sent.push(kind.clone());
            match kind.as_str() {
                "offer" => {
                    value.as_object_mut().unwrap().remove("text");
                    value.as_object_mut().unwrap().remove("expiresAtUnixMs");
                    value["type"] = "ready".into();
                    match self.failure {
                        "revision" => value["revision"] = "b".repeat(64).into(),
                        "request" => {
                            value["request"] = "00000000-0000-4000-8000-000000000002".into()
                        }
                        "session" => {
                            value["session"] = "00000000-0000-4000-8000-000000000002".into()
                        }
                        "range" => value["end"] = 1.into(),
                        "extra" => value["text"] = "not permitted".into(),
                        "cancel" => self.live.set(false),
                        "missingReady" => {
                            self.input = Cursor::new(vec![]);
                            return Ok(());
                        }
                        _ => {}
                    }
                }
                "commit" => {
                    value.as_object_mut().unwrap().retain(|k, _| {
                        ["type", "version", "request", "session", "document"].contains(&k.as_str())
                    });
                    value["type"] = "result".into();
                    value["status"] = if self.failure == "refused" {
                        "refused"
                    } else {
                        "applied"
                    }
                    .into();
                    if self.failure == "lostResult" {
                        self.input = Cursor::new(vec![]);
                        return Ok(());
                    }
                    if self.failure == "badResult" {
                        value["request"] = "changed".into();
                    }
                }
                "reject" => return Ok(()),
                _ => panic!("unexpected message kind"),
            }
            let mut bytes = Vec::new();
            wire::write(&mut bytes, &value)?;
            self.input = Cursor::new(bytes);
            Ok(())
        }
    }
    fn context() -> Context {
        Context {
            session: "00000000-0000-4000-8000-000000000001".into(),
            document: "00000000-0000-4000-8000-000000000001".into(),
            revision: "a".repeat(64),
            start: 0,
            end: 0,
            length: 0,
        }
    }
    fn fixture<'a>(failure: &'a str, live: &'a Cell<bool>) -> Fixture<'a> {
        Fixture {
            input: Cursor::new(vec![]),
            pending: vec![],
            sent: vec![],
            failure,
            live,
        }
    }
    #[test]
    fn cancellation_and_expiry_before_offer_disclose_no_replacement() {
        for expired in [true, false] {
            let live = Cell::new(expired);
            let mut io = fixture("", &live);
            let deadline = if expired {
                Instant::now() - Duration::from_millis(1)
            } else {
                Instant::now() + Duration::from_secs(1)
            };
            assert!(exchange(&mut io, &context(), "synthetic", deadline, || live.get()).is_err());
            assert!(
                io.sent.is_empty(),
                "no text may be disclosed after invalidation"
            );
        }
    }
    #[test]
    fn valid_exchange_is_single_use_and_failed_ack_never_repeats_commit() {
        for (failure, expected) in [
            ("", Outcome::Applied),
            ("refused", Outcome::Refused),
            ("lostResult", Outcome::Unknown),
            ("badResult", Outcome::Unknown),
        ] {
            let live = Cell::new(true);
            let mut io = fixture(failure, &live);
            assert_eq!(
                exchange(
                    &mut io,
                    &context(),
                    "synthetic",
                    Instant::now() + Duration::from_secs(1),
                    || live.get()
                )
                .unwrap(),
                expected
            );
            assert_eq!(io.sent, ["offer", "commit"]);
        }
    }
    #[test]
    fn stale_or_malformed_readiness_never_dispatches_a_commit() {
        for failure in [
            "revision",
            "request",
            "session",
            "range",
            "extra",
            "cancel",
            "missingReady",
        ] {
            let live = Cell::new(true);
            let mut io = fixture(failure, &live);
            assert!(exchange(
                &mut io,
                &context(),
                "synthetic",
                Instant::now() + Duration::from_secs(1),
                || live.get()
            )
            .is_err());
            assert!(!io.sent.iter().any(|s| s == "commit"));
        }
    }
}
