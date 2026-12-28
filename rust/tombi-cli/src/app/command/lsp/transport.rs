//! The communication channels recommended by the "Implementation Considerations"
//! of the LSP specification.
//!
//! For `--pipe` and `--socket` the client listens and the server connects,
//! as `vscode-languageclient` expects.

use std::path::{Path, PathBuf};

use clap::{CommandFactory as _, error::ErrorKind};

use super::node_ipc;

#[derive(Debug, clap::Args)]
pub struct TransportArgs {
    /// Communicate over stdin and stdout (default)
    #[arg(long, group = "transport")]
    stdio: bool,

    /// Connect to the named pipe (Windows) or the socket file (Linux, macOS) of the client
    #[arg(long, group = "transport", value_name = "NAME")]
    pipe: Option<PathBuf>,

    /// Connect to the port of the client on 127.0.0.1
    #[arg(
        long,
        group = "transport",
        value_name = "PORT",
        num_args = 0..=1,
        value_parser = clap::value_parser!(u16).range(1..),
    )]
    socket: Option<Option<u16>>,

    /// Port for `--socket`, which may be omitted
    #[arg(
        long,
        value_name = "PORT",
        conflicts_with_all = ["stdio", "pipe", "node_ipc"],
        value_parser = clap::value_parser!(u16).range(1..),
    )]
    port: Option<u16>,

    /// Use the IPC channel of the parent Node.js process (not supported on Windows)
    #[arg(long, group = "transport")]
    node_ipc: bool,
}

#[derive(Debug)]
pub enum Transport {
    Stdio,
    Pipe(PathBuf),
    Socket(u16),
    NodeIpc(node_ipc::Channel),
}

impl TryFrom<TransportArgs> for Transport {
    type Error = clap::Error;

    fn try_from(args: TransportArgs) -> Result<Self, Self::Error> {
        if args.node_ipc {
            return node_ipc::Channel::from_env()
                .map(Self::NodeIpc)
                .map_err(|reason| {
                    usage_error(
                        ErrorKind::InvalidValue,
                        format!("--node-ipc is unavailable: {reason}"),
                    )
                });
        }
        if let Some(name) = args.pipe {
            return Ok(Self::Pipe(name));
        }
        match (args.socket, args.port) {
            (None, None) => Ok(Self::Stdio),
            (Some(Some(port)), None) | (None | Some(None), Some(port)) => Ok(Self::Socket(port)),
            (Some(None), None) => Err(usage_error(
                ErrorKind::MissingRequiredArgument,
                "--socket requires a port, as `--socket <PORT>` or `--port <PORT>`",
            )),
            (Some(Some(_)), Some(_)) => Err(usage_error(
                ErrorKind::ArgumentConflict,
                "the port cannot be given by both --socket and --port",
            )),
        }
    }
}

fn usage_error(kind: ErrorKind, message: impl std::fmt::Display) -> clap::Error {
    let mut command = crate::app::Args::command();
    command.build();
    command
        .find_subcommand("lsp")
        .cloned()
        .unwrap_or(command)
        .error(kind, message)
}

pub async fn connect_socket(port: u16) -> Result<tokio::net::TcpStream, crate::Error> {
    let address = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, port));
    let connect = async {
        let stream = tokio::net::TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        Ok(stream)
    };
    connect
        .await
        .map_err(|source| crate::Error::LspConnectFailed {
            address: address.to_string(),
            source,
        })
}

pub async fn connect_pipe(
    name: &Path,
) -> Result<impl tokio::io::AsyncRead + tokio::io::AsyncWrite + use<>, crate::Error> {
    open_pipe(name)
        .await
        .map_err(|source| crate::Error::LspConnectFailed {
            address: name.display().to_string(),
            source,
        })
}

#[cfg(unix)]
async fn open_pipe(name: &Path) -> std::io::Result<tokio::net::UnixStream> {
    tokio::net::UnixStream::connect(name).await
}

#[cfg(windows)]
async fn open_pipe(
    name: &Path,
) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

    const MAX_ATTEMPTS: usize = 50;
    const RETRY_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

    let mut attempt = 1;
    loop {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(name) {
            // Every instance of the pipe is taken; the client may offer another.
            Err(error)
                if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && attempt < MAX_ATTEMPTS =>
            {
                attempt += 1;
                tokio::time::sleep(RETRY_INTERVAL).await;
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    fn parse(args: &[&str]) -> Result<Transport, clap::Error> {
        let args =
            crate::app::Args::try_parse_from(["tombi", "lsp"].into_iter().chain(args.to_vec()))?;
        let crate::app::command::TomlCommand::Lsp(args) = args.subcommand else {
            unreachable!("the subcommand is always `lsp`");
        };
        args.transport.try_into()
    }

    #[test]
    fn transport_is_stdio_unless_another_one_is_named() {
        for (args, expected) in [
            (&[][..], "Stdio"),
            (&["--stdio"], "Stdio"),
            (&["--pipe", "/tmp/a=b.sock"], "Pipe(\"/tmp/a=b.sock\")"),
            (&["--pipe=/tmp/a=b.sock"], "Pipe(\"/tmp/a=b.sock\")"),
            (&["--socket", "5007"], "Socket(5007)"),
            (&["--socket=5007"], "Socket(5007)"),
            (&["--socket", "--port=5007"], "Socket(5007)"),
            (&["--port", "5007", "--socket"], "Socket(5007)"),
            (&["--port=5007"], "Socket(5007)"),
        ] {
            let transport = parse(args).unwrap_or_else(|error| panic!("{args:?}: {error}"));
            pretty_assertions::assert_eq!(format!("{transport:?}"), expected, "{args:?}");
        }
    }

    #[test]
    fn invalid_transport_is_a_usage_error() {
        for (args, expected) in [
            (&["--http"][..], ErrorKind::UnknownArgument),
            (&["--pipe"], ErrorKind::InvalidValue),
            (&["--pipe="], ErrorKind::InvalidValue),
            (&["--port"], ErrorKind::InvalidValue),
            (&["--socket"], ErrorKind::MissingRequiredArgument),
            (&["--socket=0"], ErrorKind::ValueValidation),
            (&["--port=65536"], ErrorKind::ValueValidation),
            (&["--socket=1", "--port=2"], ErrorKind::ArgumentConflict),
            (&["--stdio", "--node-ipc"], ErrorKind::ArgumentConflict),
            (&["--stdio", "--socket=1"], ErrorKind::ArgumentConflict),
            (&["--stdio", "--port=1"], ErrorKind::ArgumentConflict),
            (&["--clientProcessId=0"], ErrorKind::ValueValidation),
        ] {
            let error = parse(args).expect_err(&format!("{args:?} must be refused"));
            pretty_assertions::assert_eq!(error.kind(), expected, "{args:?}");
            pretty_assertions::assert_eq!(error.exit_code(), 2, "{args:?}");
        }
    }
}
