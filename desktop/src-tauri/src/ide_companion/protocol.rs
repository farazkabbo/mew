//! Strict bounded source-edit messages. Never log these objects or bytes.
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
pub const MAX_FRAME: usize = 131072;
#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Incoming {
    #[serde(rename = "watch", rename_all = "camelCase")]
    Watch {
        version: u32,
        ide_pid: i32,
        after: String,
    },
    #[serde(rename = "rewrite", rename_all = "camelCase")]
    Rewrite {
        version: u32,
        ide: String,
        ide_pid: i32,
        session: String,
        document: String,
        revision: String,
        start: u32,
        end: u32,
        length: u32,
    },
    #[serde(rename = "hello", rename_all = "camelCase")]
    Hello {
        version: u32,
        ide: String,
        #[serde(default)]
        automatic: bool,
        #[serde(default)]
        prepared: Option<String>,
        #[serde(default)]
        captured_at_unix_ms: Option<u64>,
        session: String,
        ide_pid: i32,
        document: String,
        revision: String,
        start: u32,
        end: u32,
        length: u32,
    },
    #[serde(rename = "ready")]
    Ready {
        version: u32,
        request: String,
        session: String,
        document: String,
        revision: String,
        start: u32,
        end: u32,
        length: u32,
    },
    #[serde(rename = "result")]
    Result {
        version: u32,
        request: String,
        session: String,
        document: String,
        status: String,
    },
}
#[derive(Clone, PartialEq, Eq)]
pub struct Context {
    pub session: String,
    pub document: String,
    pub revision: String,
    pub start: u32,
    pub end: u32,
    pub length: u32,
}
pub fn id(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}
impl Context {
    pub fn valid(&self) -> bool {
        id(&self.session)
            && id(&self.document)
            && self.revision.len() == 64
            && self
                .revision
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && self.start <= self.end
            && self.end <= self.length
            && self.length <= 4_000_000
    }
}
pub fn valid_text(s: &str) -> bool {
    let n = s.chars().count();
    (1..=12000).contains(&n)
        && !s
            .chars()
            .any(|c| c == '\0' || (c < ' ' && !matches!(c, '\t' | '\r' | '\n')))
}
pub fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid IDE companion message")
}
pub fn read_frame(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0; 4];
    r.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    if n == 0 || n > MAX_FRAME {
        return Err(invalid());
    }
    let mut bytes = vec![0; n];
    if let Err(error) = r.read_exact(&mut bytes) {
        for byte in &mut bytes {
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
        return Err(error);
    }
    Ok(bytes)
}
pub fn read(r: &mut impl Read) -> io::Result<Incoming> {
    serde_json::from_slice(&read_frame(r)?).map_err(|_| invalid())
}
pub fn write<T: Serialize>(w: &mut impl Write, message: &T) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(message).map_err(|_| invalid())?;
    let result = (|| {
        if bytes.is_empty() || bytes.len() > MAX_FRAME {
            return Err(invalid());
        }
        w.write_all(&(bytes.len() as u32).to_le_bytes())?;
        w.write_all(&bytes)?;
        w.flush()
    })();
    for b in &mut bytes {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watch_and_explicit_auto_hello_have_distinct_strict_shapes() {
        assert!(serde_json::from_str::<Incoming>(
            r#"{"type":"watch","version":1,"idePid":42,"after":""}"#
        )
        .is_ok());
        assert!(serde_json::from_str::<Incoming>(
            r#"{"type":"watch","version":1,"idePid":42,"text":"forbidden"}"#
        )
        .is_err());
        assert!(serde_json::from_str::<Incoming>(r#"{"type":"hello","version":1,"ide":"jetbrains","idePid":42,"session":"x","document":"x","revision":"x","start":0,"end":0,"length":0,"automatic":true}"#).is_ok());
    }
    #[test]
    fn rewrite_handshake_metadata_never_carries_the_excerpt() {
        let request = r#"{"type":"rewrite","version":1,"ide":"nova","idePid":42,"session":"x","document":"x","revision":"x","start":1,"end":2,"length":10}"#;
        assert!(matches!(
            serde_json::from_str::<Incoming>(request),
            Ok(Incoming::Rewrite { .. })
        ));
        let with_text = request.replace("\"length\":10", "\"length\":10,\"selection\":\"private\"");
        assert!(serde_json::from_str::<Incoming>(&with_text).is_err());
    }
    #[test]
    fn strict_context_and_text_bounds() {
        let mut c = Context {
            session: "01234567-89ab-cdef-0123-456789abcdef".into(),
            document: "01234567-89ab-cdef-0123-456789abcdef".into(),
            revision: "a".repeat(64),
            start: 0,
            end: 0,
            length: 0,
        };
        assert!(c.valid());
        c.end = 1;
        assert!(!c.valid());
        assert!(!id("01234567-89AB-cdef-0123-456789abcdef"));
        assert!(valid_text("\tlet a = \"😀\";\n"));
        for s in ["", "\0", "\u{1b}"] {
            assert!(!valid_text(s));
        }
        assert!(!valid_text(&"a".repeat(12001)));
    }
    #[test]
    fn parser_denies_extra_fields_partial_frames_and_large_frames() {
        let data=br#"{"type":"result","version":1,"request":"x","session":"x","document":"x","status":"applied","text":"secret"}"#;
        assert!(serde_json::from_slice::<Incoming>(data).is_err());
        assert!(read_frame(&mut &131073u32.to_le_bytes()[..]).is_err());
        assert!(read_frame(&mut &[1, 0, 0, 0][..]).is_err());
    }
}
