mod client_process;
mod node_ipc;
mod transport;

use crate::app::CommonArgs;
use tower::ServiceExt as _;
use transport::{Transport, TransportArgs};

/// Run TOML Language Server.
#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    transport: TransportArgs,

    /// Exit when the process with this ID, usually the editor, is gone
    #[arg(
        long = "clientProcessId",
        value_name = "PID",
        value_parser = clap::value_parser!(u32).range(1..=i32::MAX as i64),
    )]
    client_process_id: Option<u32>,

    #[command(flatten)]
    common: CommonArgs,
}

pub fn run(args: impl Into<Args>) -> Result<(), crate::Error> {
    let args: Args = args.into();
    let transport = Transport::try_from(args.transport).unwrap_or_else(|error| error.exit());
    if let Some(id) = args.client_process_id {
        client_process::watch(id)?;
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    let result = runtime.block_on(async move {
        log::info!(
            "starting Tombi Language Server version \"{}\".",
            env!("CARGO_PKG_VERSION")
        );

        let (service, socket) =
            tombi_lsp::lsp_service(args.common.offline, args.common.cache_options());
        match transport {
            Transport::Stdio => {
                serve(tokio::io::stdin(), tokio::io::stdout(), socket, service).await;
            }
            Transport::Pipe(name) => {
                let (input, output) = tokio::io::split(transport::connect_pipe(&name).await?);
                serve(input, output, socket, service).await;
            }
            Transport::Socket(port) => {
                let (input, output) = transport::connect_socket(port).await?.into_split();
                serve(input, output, socket, service).await;
            }
            Transport::NodeIpc(channel) => channel.serve(socket, service).await?,
        }

        log::info!("stopped Tombi LSP server.");

        Ok(())
    });

    runtime.shutdown_timeout(std::time::Duration::from_secs(1));

    result
}

async fn serve<I, O>(
    input: I,
    output: O,
    socket: tower_lsp_server::ClientSocket,
    service: tower_lsp_server::LspService<tombi_lsp::Backend>,
) where
    I: tokio::io::AsyncRead + Unpin,
    O: tokio::io::AsyncWrite,
{
    let (exit_tx, exit_rx) = tokio::sync::oneshot::channel();
    let mut exit_tx = Some(exit_tx);
    let service = service.map_request(move |request: tower_lsp_server::jsonrpc::Request| {
        if request.method() == "exit"
            && let Some(exit_tx) = exit_tx.take()
        {
            let _ = exit_tx.send(());
        }
        request
    });

    tokio::select! {
        _ = tower_lsp_server::Server::new(input, output, socket).serve(service) => {}
        _ = exit_rx => {}
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::AsyncWriteExt as _;

    #[tokio::test]
    async fn exit_notification_stops_server_while_input_remains_open() {
        let (mut client_input, server_input) = tokio::io::duplex(1024);
        let (server_output, _client_output) = tokio::io::duplex(1024);
        let (service, socket) = tombi_lsp::lsp_service(true, tombi_cache::Options::default());

        client_input
            .write_all(b"Content-Length: 33\r\n\r\n{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}")
            .await
            .unwrap();

        tokio::time::timeout(
            Duration::from_secs(1),
            super::serve(server_input, server_output, socket, service),
        )
        .await
        .expect("the server must not wait for the client to close stdin");
    }
}
