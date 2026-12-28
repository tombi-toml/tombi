//! The IPC channel that a Node.js parent opens with an `ipc` stdio entry.
//!
//! On Unix it is a socket whose descriptor is in `NODE_CHANNEL_FD`, and with the
//! default `json` serialization a message is one line of JSON. libuv frames the
//! channel with a private format on Windows, which is not supported.

#[cfg(unix)]
pub use unix::Channel;
#[cfg(not(unix))]
pub use unsupported::Channel;

#[cfg(not(unix))]
mod unsupported {
    #[derive(Debug)]
    pub enum Channel {}

    impl Channel {
        pub fn from_env() -> Result<Self, &'static str> {
            Err("this platform is not supported")
        }

        pub async fn serve(
            self,
            _socket: tower_lsp_server::ClientSocket,
            _service: tower_lsp_server::LspService<tombi_lsp::Backend>,
        ) -> std::io::Result<()> {
            match self {}
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::{
        os::{
            fd::{FromRawFd as _, OwnedFd, RawFd},
            unix::net::UnixStream,
        },
        time::Duration,
    };

    use tokio::io::{
        AsyncBufRead, AsyncBufReadExt as _, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _,
        BufReader,
    };

    const BUFFER_SIZE: usize = 64 * 1024;
    /// How long a client that stopped reading may delay the exit.
    const FLUSH_TIMEOUT: Duration = Duration::from_secs(1);
    /// Messages of Node.js itself, which `process.on("message")` does not deliver either.
    const INTERNAL_MESSAGE_PREFIX: &[u8] = b"{\"cmd\":\"NODE_";

    #[derive(Debug)]
    pub struct Channel(UnixStream);

    impl Channel {
        /// Call this before anything else opens a descriptor: a stale
        /// `NODE_CHANNEL_FD` could otherwise name a descriptor of our own.
        pub fn from_env() -> Result<Self, &'static str> {
            if std::env::var_os("NODE_CHANNEL_SERIALIZATION_MODE")
                .is_some_and(|mode| mode != "json")
            {
                return Err("only the `json` serialization is supported");
            }
            let fd = std::env::var("NODE_CHANNEL_FD")
                .ok()
                .and_then(|fd| fd.parse::<RawFd>().ok())
                .filter(|fd| *fd >= 0)
                .ok_or("the parent process did not open an IPC channel")?;

            Self::from_raw_fd(fd).map_err(|_| "NODE_CHANNEL_FD is not a connected stream socket")
        }

        fn from_raw_fd(fd: RawFd) -> std::io::Result<Self> {
            // `fd` may be closed, so it must not become a `BorrowedFd`.
            // SAFETY: The call takes no pointers and fails with EBADF if `fd` is not open.
            let fd = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
            if fd == -1 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: `fcntl` returned a new descriptor that nothing else owns.
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            if rustix::net::sockopt::socket_type(&fd)? != rustix::net::SocketType::STREAM {
                return Err(std::io::ErrorKind::InvalidInput.into());
            }
            let stream = UnixStream::from(fd);
            // Fails if the descriptor is not a connected Unix socket.
            stream.peer_addr()?;
            stream.set_nonblocking(true)?;
            Ok(Self(stream))
        }

        pub async fn serve(
            self,
            socket: tower_lsp_server::ClientSocket,
            service: tower_lsp_server::LspService<tombi_lsp::Backend>,
        ) -> std::io::Result<()> {
            let (lines_input, lines_output) =
                tokio::net::UnixStream::from_std(self.0)?.into_split();
            let (frames_output, server_input) = tokio::io::duplex(BUFFER_SIZE);
            let (server_output, frames_input) = tokio::io::duplex(BUFFER_SIZE);

            tokio::spawn(lines_to_frames(BufReader::new(lines_input), frames_output));
            let output = tokio::spawn(frames_to_lines(BufReader::new(frames_input), lines_output));

            super::super::serve(server_input, server_output, socket, service).await;
            let _ = tokio::time::timeout(FLUSH_TIMEOUT, output).await;

            Ok(())
        }
    }

    async fn lines_to_frames(
        mut lines: impl AsyncBufRead + Unpin,
        mut frames: impl AsyncWrite + Unpin,
    ) -> std::io::Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            lines.read_until(b'\n', &mut line).await?;
            // The channel ended. A line that was left unfinished is not a message.
            if line.pop() != Some(b'\n') {
                return Ok(());
            }
            if line.is_empty() || line.starts_with(INTERNAL_MESSAGE_PREFIX) {
                continue;
            }
            let header = format!("Content-Length: {}\r\n\r\n", line.len());
            frames.write_all(header.as_bytes()).await?;
            frames.write_all(&line).await?;
        }
    }

    async fn frames_to_lines(
        mut frames: impl AsyncBufRead + Unpin,
        mut lines: impl AsyncWrite + Unpin,
    ) -> std::io::Result<()> {
        let mut header = String::new();
        let mut line = Vec::new();
        loop {
            let mut content_length = None;
            loop {
                header.clear();
                if frames.read_line(&mut header).await? == 0 {
                    return Ok(());
                }
                match header.trim_end().split_once(':') {
                    Some((name, value)) if name.eq_ignore_ascii_case("Content-Length") => {
                        content_length = value.trim().parse::<usize>().ok();
                    }
                    Some(_) => {}
                    None => break,
                }
            }
            let content_length = content_length.ok_or(std::io::ErrorKind::InvalidData)?;
            line.resize(content_length, 0);
            frames.read_exact(&mut line).await?;
            // The server writes compact JSON, which has no line break.
            line.push(b'\n');
            lines.write_all(&line).await?;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[tokio::test]
        async fn lines_are_read_as_frames_without_internal_messages() {
            let lines =
                "{\"a\":1}\n{\"cmd\":\"NODE_HANDLE\"}\n\n{\"b\":\"é\"}\n{\"unfinished\"".as_bytes();
            let mut frames = Vec::new();
            lines_to_frames(lines, &mut frames).await.unwrap();

            pretty_assertions::assert_eq!(
                String::from_utf8(frames).unwrap(),
                "Content-Length: 7\r\n\r\n{\"a\":1}Content-Length: 10\r\n\r\n{\"b\":\"é\"}"
            );
        }

        #[tokio::test]
        async fn frames_are_written_as_lines() {
            let frames =
                "Content-Length: 7\r\n\r\n{\"a\":1}Content-Length: 10\r\n\r\n{\"b\":\"é\"}"
                    .as_bytes();
            let mut lines = Vec::new();
            // A small buffer cuts the frames at arbitrary points.
            frames_to_lines(BufReader::with_capacity(3, frames), &mut lines)
                .await
                .unwrap();

            pretty_assertions::assert_eq!(
                String::from_utf8(lines).unwrap(),
                "{\"a\":1}\n{\"b\":\"é\"}\n"
            );
        }

        #[test]
        fn channel_must_be_a_connected_stream_socket() {
            use std::os::fd::AsRawFd as _;

            let (socket, _peer) = UnixStream::pair().unwrap();
            assert!(Channel::from_raw_fd(socket.as_raw_fd()).is_ok());

            let file = tempfile::tempfile().unwrap();
            assert!(Channel::from_raw_fd(file.as_raw_fd()).is_err());

            let (datagram, _peer) = std::os::unix::net::UnixDatagram::pair().unwrap();
            assert!(Channel::from_raw_fd(datagram.as_raw_fd()).is_err());

            let directory = tempfile::tempdir().unwrap();
            let listener =
                std::os::unix::net::UnixListener::bind(directory.path().join("lsp.sock")).unwrap();
            assert!(Channel::from_raw_fd(listener.as_raw_fd()).is_err());

            assert!(Channel::from_raw_fd(1_000_000_000).is_err());
        }
    }
}
