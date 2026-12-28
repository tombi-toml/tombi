//! One LSP session over each channel that `tombi lsp` can be told to use.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tombi_test_lib::TestCacheHome;

const TIMEOUT: Duration = Duration::from_secs(20);

struct Server {
    child: Child,
    /// Dropped with the server, which stops the watchdog.
    _watchdog: Sender<()>,
    _cache_home: TestCacheHome,
}

impl Server {
    fn start(args: &[&str]) -> Self {
        Self::start_with(args, |_| {})
    }

    fn start_with(args: &[&str], configure: impl FnOnce(&mut Command)) -> Self {
        let cache_home = TestCacheHome::new();
        let mut command = Command::new(env!("CARGO_BIN_EXE_tombi"));
        command
            .args(["lsp", "--offline"])
            .args(args)
            .current_dir(cache_home.xdg_cache_home_path())
            .env_remove("NODE_CHANNEL_FD")
            .env_remove("NODE_CHANNEL_SERIALIZATION_MODE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        configure(&mut command);
        Self {
            child: command.spawn().unwrap(),
            _watchdog: start_watchdog(),
            _cache_home: cache_home,
        }
    }

    fn wait(&mut self) -> ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "the server did not exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Only the channel carries messages.
    fn assert_silent_stdout(&mut self) {
        let mut stdout = Vec::new();
        self.child
            .stdout
            .take()
            .unwrap()
            .read_to_end(&mut stdout)
            .unwrap();
        pretty_assertions::assert_eq!(String::from_utf8(stdout).unwrap(), "");
    }
}

/// Fails instead of hanging in a blocking `accept` or read if the server does
/// not connect or answer.
fn start_watchdog() -> Sender<()> {
    let (sender, receiver) = channel();
    let test = std::thread::current().name().unwrap_or_default().to_owned();
    std::thread::spawn(move || {
        if receiver.recv_timeout(TIMEOUT * 2) == Err(RecvTimeoutError::Timeout) {
            // `eprintln!` would be captured by the test harness and lost in the abort.
            let _ = writeln!(
                std::io::stderr(),
                "{test}: the server did not connect or answer in time"
            );
            std::process::abort();
        }
    });
    sender
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write_frame(output: &mut dyn Write, message: &Value) {
    let body = message.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    output.flush().unwrap();
}

fn read_frame(input: &mut dyn BufRead) -> Value {
    let mut length = None;
    loop {
        let mut header = String::new();
        assert_ne!(input.read_line(&mut header).unwrap(), 0, "channel closed");
        if header == "\r\n" {
            break;
        }
        if let Some(value) = header.strip_prefix("Content-Length: ") {
            length = Some(value.trim().parse().unwrap());
        }
    }
    let mut body = vec![0; length.unwrap()];
    input.read_exact(&mut body).unwrap();
    serde_json::from_slice(&body).unwrap()
}

fn initialize_request() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "processId": null, "rootUri": null, "capabilities": {} },
    })
}

fn talk(
    input: impl Read,
    mut output: impl Write,
    read: fn(&mut dyn BufRead) -> Value,
    write: fn(&mut dyn Write, &Value),
) {
    let mut input = BufReader::new(input);
    for message in [
        initialize_request(),
        json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "shutdown" }),
        json!({ "jsonrpc": "2.0", "method": "exit" }),
    ] {
        write(&mut output, &message);
        let Some(id) = message.get("id") else {
            continue;
        };
        loop {
            let answer = read(&mut input);
            if answer.get("method").is_none() && answer.get("id") == Some(id) {
                assert!(answer.get("result").is_some(), "{answer}");
                break;
            }
        }
    }
}

macro_rules! test_stdio {
    (#[test] fn $name:ident($args:expr);) => {
        #[test]
        fn $name() {
            let mut server = Server::start(&$args);
            // Both ends stay open: the `exit` notification alone must end the server.
            talk(
                server.child.stdout.as_mut().unwrap(),
                server.child.stdin.as_mut().unwrap(),
                read_frame,
                write_frame,
            );
            assert!(server.wait().success());
        }
    };
}

macro_rules! test_socket {
    (#[test] fn $name:ident($($arg:literal),+);) => {
        #[test]
        fn $name() {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port().to_string();
            let args = [$($arg.replace("{port}", &port)),+];
            let mut server = Server::start(&args.each_ref().map(String::as_str));
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            talk(&stream, &stream, read_frame, write_frame);
            assert!(server.wait().success());
            server.assert_silent_stdout();
        }
    };
}

test_stdio! {
    #[test]
    fn stdio_is_the_default([]);
}

test_stdio! {
    #[test]
    fn stdio_can_be_named(["--stdio"]);
}

test_socket! {
    #[test]
    fn socket_with_port_value("--socket={port}");
}

test_socket! {
    #[test]
    fn socket_with_port_option("--socket", "--port", "{port}");
}

#[test]
fn closing_the_channel_ends_the_server() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut server = Server::start(&[&format!("--socket={port}")]);
    drop(listener.accept().unwrap());
    assert!(server.wait().success());
}

#[test]
fn client_that_does_not_listen_is_an_error() {
    let mut server = Server::start(&["--pipe", "no-such-pipe"]);
    pretty_assertions::assert_eq!(server.wait().code(), Some(1));
}

#[test]
fn node_ipc_without_a_node_parent_is_a_usage_error() {
    let mut server = Server::start(&["--node-ipc"]);
    pretty_assertions::assert_eq!(server.wait().code(), Some(2));
}

#[cfg(unix)]
mod unix {
    use std::os::{
        fd::OwnedFd,
        unix::net::{UnixListener, UnixStream},
    };

    use super::*;

    fn write_line(output: &mut dyn Write, message: &Value) {
        writeln!(output, "{message}").unwrap();
    }

    fn read_line(input: &mut dyn BufRead) -> Value {
        let mut line = String::new();
        assert_ne!(input.read_line(&mut line).unwrap(), 0, "channel closed");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn pipe() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("lsp.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let mut server = Server::start(&["--pipe", path.to_str().unwrap()]);
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        talk(&stream, &stream, read_frame, write_frame);
        assert!(server.wait().success());
        server.assert_silent_stdout();
    }

    #[test]
    fn node_ipc() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(TIMEOUT)).unwrap();
        // Passed as stdin, the only way to hand down a descriptor with std alone.
        let mut server = Server::start_with(&["--node-ipc"], |command| {
            command
                .stdin(OwnedFd::from(theirs))
                .env("NODE_CHANNEL_FD", "0")
                .env("NODE_CHANNEL_SERIALIZATION_MODE", "json");
        });
        talk(&ours, &ours, read_line, write_line);
        assert!(server.wait().success());
        server.assert_silent_stdout();
    }

    #[test]
    fn server_ends_with_the_client_process() {
        let mut client = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        let mut server = Server::start(&["--stdio", &format!("--clientProcessId={}", client.id())]);
        write_frame(server.child.stdin.as_mut().unwrap(), &initialize_request());
        let answer = read_frame(&mut BufReader::new(server.child.stdout.as_mut().unwrap()));
        client.kill().unwrap();
        pretty_assertions::assert_eq!(answer["id"], 1);
        // The stdin of the server is still open: only the watch ends it, even
        // though the client is not reaped yet.
        let status = server.wait();
        client.wait().unwrap();
        pretty_assertions::assert_eq!(status.code(), Some(1));
    }
}
