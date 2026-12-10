use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    time::Instant,
};
pub struct DeadlineIo<'a> {
    socket: &'a mut UnixStream,
    deadline: Instant,
}
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}
unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: u32, timeout_ms: i32) -> i32;
}
impl<'a> DeadlineIo<'a> {
    pub fn new(socket: &'a mut UnixStream, deadline: Instant) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        Ok(Self { socket, deadline })
    }
    fn wait(&self, events: i16) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        loop {
            let remaining = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))?;
            let milliseconds = remaining
                .as_millis()
                .saturating_add(1)
                .min(i32::MAX as u128) as i32;
            let mut fd = PollFd {
                fd: self.socket.as_raw_fd(),
                events,
                revents: 0,
            };
            let ready = unsafe { poll(&mut fd, 1, milliseconds) };
            if Instant::now() >= self.deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if ready > 0 {
                if fd.revents & 0x20 != 0 {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                // HUP/ERR still permit a final buffered read; the actual I/O reports EOF/error.
                return Ok(());
            }
            if ready == 0 {
                continue;
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}
impl Read for DeadlineIo<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        loop {
            self.wait(1)?;
            match self.socket.read(bytes) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                result => return result,
            }
        }
    }
}
impl Write for DeadlineIo<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        loop {
            self.wait(4)?;
            match self.socket.write(bytes) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                result => return result,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn partial_frame_and_slow_reader_share_one_absolute_deadline() {
        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        writer.write_all(&[1, 2]).unwrap();
        let deadline = Instant::now() + Duration::from_millis(40);
        let mut io = DeadlineIo::new(&mut reader, deadline).unwrap();
        let mut bytes = [0; 3];
        assert_eq!(
            io.read_exact(&mut bytes).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(&bytes[..2], &[1, 2]);
        assert_eq!(
            io.write_all(b"late").unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn a_closed_peer_still_delivers_its_final_buffered_frame() {
        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        writer.write_all(b"done").unwrap();
        drop(writer);
        let mut io = DeadlineIo::new(&mut reader, Instant::now() + Duration::from_secs(1)).unwrap();
        let mut bytes = [0; 4];
        io.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"done");
        assert_eq!(io.read(&mut bytes).unwrap(), 0);
    }
}
