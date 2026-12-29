//! Fixed subset of Clementine's public remotecontrolmessages.proto. No library, files,
//! playlist contents, downloads, streaming, URLs or arbitrary remote commands are requested.
use super::super::{safe_text, source};
use super::Failure;
use super::{failure, Snapshot, Transport};
use crate::screen::music::Control;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
const MAX_FRAME: usize = 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Fixed,
}
fn varint(bytes: &[u8], position: &mut usize) -> Result<u64, Failure> {
    let mut value = 0;
    for shift in (0..70).step_by(7) {
        let byte = *bytes.get(*position).ok_or(Failure::Unavailable)?;
        *position += 1;
        if shift == 63 && byte > 1 {
            return Err(Failure::Unavailable);
        }
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(Failure::Unavailable)
}
fn fields(bytes: &[u8]) -> Result<Vec<(u32, Field<'_>)>, Failure> {
    let mut out = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        if out.len() >= 256 {
            return Err(Failure::Unavailable);
        }
        let key = varint(bytes, &mut position)?;
        let number = u32::try_from(key >> 3).map_err(|_| Failure::Unavailable)?;
        if number == 0 || number >= (1 << 29) {
            return Err(Failure::Unavailable);
        }
        let field = match key & 7 {
            0 => Field::Number(varint(bytes, &mut position)?),
            1 | 5 => {
                let size = if key & 7 == 1 { 8 } else { 4 };
                position = position
                    .checked_add(size)
                    .filter(|v| *v <= bytes.len())
                    .ok_or(Failure::Unavailable)?;
                Field::Fixed
            }
            2 => {
                let length = usize::try_from(varint(bytes, &mut position)?)
                    .map_err(|_| Failure::Unavailable)?;
                let end = position
                    .checked_add(length)
                    .filter(|v| *v <= bytes.len())
                    .ok_or(Failure::Unavailable)?;
                let value = &bytes[position..end];
                position = end;
                Field::Bytes(value)
            }
            _ => return Err(Failure::Unavailable),
        };
        out.push((number, field));
    }
    Ok(out)
}
fn single<'a>(fields: &[(u32, Field<'a>)], number: u32) -> Result<Option<Field<'a>>, Failure> {
    let mut matches = fields.iter().filter(|v| v.0 == number);
    let value = matches.next().map(|v| v.1);
    if matches.next().is_some() {
        return Err(Failure::Unavailable);
    }
    Ok(value)
}
fn number(fields: &[(u32, Field<'_>)], field: u32) -> Result<Option<u64>, Failure> {
    match single(fields, field)? {
        None => Ok(None),
        Some(Field::Number(v)) => Ok(Some(v)),
        _ => Err(Failure::Unavailable),
    }
}
fn bytes<'a>(fields: &[(u32, Field<'a>)], field: u32) -> Result<Option<&'a [u8]>, Failure> {
    match single(fields, field)? {
        None => Ok(None),
        Some(Field::Bytes(v)) => Ok(Some(v)),
        _ => Err(Failure::Unavailable),
    }
}
fn text(fields: &[(u32, Field<'_>)], field: u32, limit: usize) -> Result<Option<String>, Failure> {
    bytes(fields, field)?
        .map(|v| {
            if v.len() > limit {
                return Err(Failure::Unavailable);
            }
            std::str::from_utf8(v)
                .map(str::to_owned)
                .map_err(|_| Failure::Unavailable)
        })
        .transpose()
}
fn encode_number(output: &mut Vec<u8>, value: u64) {
    let mut value = value;
    while value >= 128 {
        output.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}
fn add_number(output: &mut Vec<u8>, field: u32, value: u64) {
    encode_number(output, u64::from(field) << 3);
    encode_number(output, value);
}
fn add_bytes(output: &mut Vec<u8>, field: u32, bytes: &[u8]) {
    encode_number(output, (u64::from(field) << 3) | 2);
    encode_number(output, bytes.len() as u64);
    output.extend_from_slice(bytes);
}
fn message(kind: u64, auth: Option<u32>) -> Vec<u8> {
    let mut output = Vec::new();
    add_number(&mut output, 1, 23);
    add_number(&mut output, 2, kind);
    if let Some(auth) = auth {
        let mut connect = Vec::new();
        add_number(&mut connect, 1, auth as u64);
        add_number(&mut connect, 2, 0);
        add_number(&mut connect, 3, 0);
        add_bytes(&mut output, 21, &connect);
    }
    output
}
fn write_frame(io: &mut impl Write, frame: &[u8]) -> Result<(), Failure> {
    // write_all continues partial bytes of this one frame; it never reconstructs/repeats it.
    io.write_all(&(frame.len() as u32).to_be_bytes())
        .and_then(|_| io.write_all(frame))
        .map_err(|e| failure(&e))
}
fn read_frame(io: &mut impl Read) -> Result<Vec<u8>, Failure> {
    let mut length = [0; 4];
    io.read_exact(&mut length).map_err(|e| failure(&e))?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(Failure::Unavailable);
    }
    let mut frame = vec![0; length];
    io.read_exact(&mut frame).map_err(|e| failure(&e))?;
    Ok(frame)
}
#[derive(Default)]
struct State {
    metadata: Option<Vec<u8>>,
    state: Option<u64>,
    server: Option<String>,
    info: bool,
}
fn parsed_snapshot(state: State) -> Result<Option<Snapshot>, Failure> {
    let playing = match state.state {
        Some(2) => true,
        Some(3) => false,
        Some(0 | 1) => return Ok(None),
        _ => return Err(Failure::Unavailable),
    };
    let metadata = state.metadata.ok_or(Failure::Unavailable)?;
    let metadata = fields(&metadata)?;
    let Some(id) = number(&metadata, 1)? else {
        return Ok(None);
    };
    let index = number(&metadata, 2)?
        .filter(|v| *v <= i32::MAX as u64)
        .ok_or(Failure::Unavailable)?;
    let title = text(&metadata, 3, 512)?
        .and_then(|s| safe_text(&s, false))
        .ok_or(Failure::Unavailable)?;
    let artist = text(&metadata, 5, 512)?
        .map(|s| safe_text(&s, true).ok_or(Failure::Unavailable))
        .transpose()?
        .unwrap_or_default();
    let raw_source = text(&metadata, 19, 2048)?.ok_or(Failure::Unavailable)?;
    let source = source(&raw_source, None).ok_or(Failure::Unavailable)?;
    let hash = Sha256::digest(
        serde_json::to_vec(&(state.server, id, index, source, &title, &artist))
            .map_err(|_| Failure::Unavailable)?,
    );
    Ok(Some(Snapshot {
        key: format!("clementine:{hash:x}"),
        title,
        artist,
        playing,
        can_next: true,
        can_previous: true,
        reported: false,
    }))
}
fn snapshot(io: &mut (impl Read + Write), auth: u32) -> Result<Option<Snapshot>, Failure> {
    write_frame(io, &message(1, Some(auth)))?;
    let mut state = State::default();
    for _ in 0..128 {
        let frame = read_frame(io)?;
        let values = fields(&frame)?;
        let kind = number(&values, 2)?.ok_or(Failure::Unavailable)?;
        if kind == 2 {
            return Err(Failure::Denied);
        }
        if kind == 40 {
            let info = fields(bytes(&values, 15)?.ok_or(Failure::Unavailable)?)?;
            state = State {
                state: number(&info, 2)?,
                server: text(&info, 7, 256)?,
                info: true,
                metadata: None,
            };
            continue;
        }
        if !state.info {
            continue;
        } // Never bind a queued previous read before its fresh INFO.
        match kind {
            41 => {
                let current = fields(bytes(&values, 16)?.ok_or(Failure::Unavailable)?)?;
                state.metadata = bytes(&current, 1)?.map(<[u8]>::to_vec);
            }
            44 => {
                let changed = fields(bytes(&values, 19)?.ok_or(Failure::Unavailable)?)?;
                state.state = number(&changed, 1)?;
            }
            20 => state.state = Some(2),
            22 => state.state = Some(3),
            23 => state.state = Some(0),
            48 => return parsed_snapshot(state),
            // Unsolicited volume/position/playlist descriptors/repeat/shuffle are discarded.
            // No library or playlist-song request is ever sent and no album art is decoded.
            6 | 27 | 28 | 42 | 45 | 46 | 47 => {}
            _ => return Err(Failure::Unavailable),
        }
    }
    Err(Failure::Unavailable)
}
fn execute<S: Read + Write>(
    io: &mut S,
    auth: u32,
    expected: Option<(&Snapshot, Control)>,
    verify: impl Fn(&S) -> Result<(), Failure>,
) -> Result<Option<Snapshot>, Failure> {
    let first = snapshot(io, auth)?;
    let second = snapshot(io, auth)?;
    if first != second {
        return Err(Failure::Changed);
    }
    if let Some((expected, control)) = expected {
        if first.as_ref() != Some(expected) {
            return Err(Failure::Changed);
        }
        verify(io)?;
        let kind = match control {
            Control::PlayPause if expected.playing => 22,
            Control::PlayPause => 20,
            Control::Next => 24,
            Control::Previous => 25,
        };
        write_frame(io, &message(kind, None))?;
        // The protocol has no per-control acknowledgement. There is no read timeout/retry
        // pretending the player executed the command; the normal next poll supplies its state.
        return Ok(None);
    }
    verify(io)?;
    Ok(first)
}
pub(super) fn run(
    mut transport: Transport<'_>,
    expected: Option<(&Snapshot, Control)>,
) -> Result<Option<Snapshot>, Failure> {
    let auth = transport.config().auth_code.ok_or(Failure::Unavailable)?;
    execute(&mut transport, auth, expected, Transport::verify)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn fixture(path: &str, playing: u64) -> Vec<u8> {
        let mut info = Vec::new();
        add_number(&mut info, 2, playing);
        add_bytes(&mut info, 7, b"synthetic-server");
        let mut msg = message(40, None);
        add_bytes(&mut msg, 15, &info);
        let mut out = Vec::new();
        write_frame(&mut out, &msg).unwrap();
        let mut metadata = Vec::new();
        add_number(&mut metadata, 1, 7);
        add_number(&mut metadata, 2, 0);
        add_bytes(&mut metadata, 3, b"Song");
        add_bytes(&mut metadata, 5, b"Artist");
        add_bytes(&mut metadata, 19, path.as_bytes());
        let mut current = Vec::new();
        add_bytes(&mut current, 1, &metadata);
        let mut msg = message(41, None);
        add_bytes(&mut msg, 16, &current);
        write_frame(&mut out, &msg).unwrap();
        write_frame(&mut out, &message(48, None)).unwrap();
        out
    }
    struct Duplex {
        input: Cursor<Vec<u8>>,
        written: Vec<u8>,
    }
    impl Read for Duplex {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(buf)
        }
    }
    impl Write for Duplex {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn duplex(path: &str, state: u64) -> Duplex {
        let input = fixture(path, state);
        Duplex {
            input: Cursor::new([input.clone(), input].concat()),
            written: Vec::new(),
        }
    }
    #[test]
    fn exact_framing_and_fixed_connect_do_not_request_playlist_contents_or_downloads() {
        let bytes = message(1, Some(123456));
        let msg = fields(&bytes).unwrap();
        assert_eq!(number(&msg, 2), Ok(Some(1)));
        let connect = fields(super::bytes(&msg, 21).unwrap().unwrap()).unwrap();
        assert_eq!(number(&connect, 1), Ok(Some(123456)));
        assert_eq!(number(&connect, 2), Ok(Some(0)));
        assert_eq!(number(&connect, 3), Ok(Some(0)));
        let mut io = duplex("file:///Users/synthetic/song.flac", 2);
        let snapshot = execute(&mut io, 123456, None, |_| Ok(())).unwrap().unwrap();
        assert!(snapshot.key.starts_with("clementine:"));
        assert!(!snapshot.key.contains("Users"));
        assert!(!snapshot.reported);
    }
    #[test]
    fn source_state_and_peer_changes_refuse_before_any_mutation() {
        let mut baseline = duplex("file:///Users/synthetic/song.flac", 2);
        let expected = execute(&mut baseline, 1, None, |_| Ok(()))
            .unwrap()
            .unwrap();
        for change in 0..3 {
            let mut io = duplex(
                if change == 0 {
                    "file:///Users/synthetic/other.flac"
                } else {
                    "file:///Users/synthetic/song.flac"
                },
                if change == 1 { 3 } else { 2 },
            );
            assert!(
                execute(&mut io, 1, Some((&expected, Control::Next)), |_| Err(
                    Failure::Cancelled
                ))
                .is_err()
            );
            let mut written = Cursor::new(io.written);
            while let Ok(frame) = read_frame(&mut written) {
                assert_eq!(number(&fields(&frame).unwrap(), 2), Ok(Some(1)));
            }
        }
    }
    #[test]
    fn all_three_controls_dispatch_one_fixed_frame_without_a_retry_or_ack_assumption() {
        let mut baseline = duplex("file:///Users/synthetic/song.flac", 2);
        let expected = execute(&mut baseline, 1, None, |_| Ok(()))
            .unwrap()
            .unwrap();
        for (control, kind) in [
            (Control::PlayPause, 22),
            (Control::Next, 24),
            (Control::Previous, 25),
        ] {
            let mut io = duplex("file:///Users/synthetic/song.flac", 2);
            assert_eq!(
                execute(&mut io, 1, Some((&expected, control)), |_| Ok(())),
                Ok(None)
            );
            let mut written = Cursor::new(io.written);
            let mut kinds = Vec::new();
            while let Ok(frame) = read_frame(&mut written) {
                kinds.push(number(&fields(&frame).unwrap(), 2).unwrap().unwrap());
            }
            assert_eq!(kinds, vec![1, 1, kind]);
        }
    }
    #[test]
    fn malformed_proto_duplicates_oversize_private_sources_and_denials_fail_closed() {
        for bad in [vec![0], vec![0x80; 11], vec![10, 255], vec![8, 1, 8, 2]] {
            let values = fields(&bad);
            assert!(values.is_err() || number(&values.unwrap(), 1).is_err());
        }
        let mut large = Cursor::new(((MAX_FRAME + 1) as u32).to_be_bytes());
        assert!(read_frame(&mut large).is_err());
        let mut io = duplex("file:///etc/private", 2);
        assert!(execute(&mut io, 1, None, |_| Ok(())).is_err());
        let mut denied = Vec::new();
        write_frame(&mut denied, &message(2, None)).unwrap();
        let mut io = Duplex {
            input: Cursor::new(denied),
            written: Vec::new(),
        };
        assert_eq!(snapshot(&mut io, 1), Err(Failure::Denied));
    }
}
