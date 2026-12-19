//! Dev tool: join the tailnet and forward one tailnet port to a local target.
//!
//! `serve --data-dir <dir> --hostname <name> --port <port> --target <host:port> [--ephemeral]`
//! The auth key comes from the environment variable `TS_AUTHKEY` and is never printed.

use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;

use heem_tailnet::{EmbeddedNode, NodeOptions, state_folder};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut data_dir = None;
    let mut hostname = String::from("heem-tailnet-serve");
    let mut port = None;
    let mut target = None;
    let mut ephemeral = false;

    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--data-dir" => data_dir = args.next().map(PathBuf::from),
            "--hostname" => hostname = args.next().ok_or("--hostname needs a value")?,
            "--port" => port = Some(args.next().ok_or("--port needs a value")?.parse::<u16>()?),
            "--target" => target = args.next(),
            "--ephemeral" => ephemeral = true,
            other => return Err(format!("unknown argument {other}").into()),
        }
    }
    let data_dir = data_dir.ok_or("--data-dir is required")?;
    let port = port.ok_or("--port is required")?;
    let target: SocketAddr = target
        .ok_or("--target is required")?
        .to_socket_addrs()?
        .next()
        .ok_or("--target does not resolve")?;
    let auth_key = std::env::var("TS_AUTHKEY").ok().filter(|k| !k.is_empty());

    // The dependency logs the auth key at trace level (`ts_control`): never enable trace.
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async move {
            let node = EmbeddedNode::start(
                &state_folder(&data_dir),
                auth_key,
                NodeOptions {
                    hostname,
                    ephemeral,
                },
            )
            .await?;
            println!("tailnet ipv4: {}", node.ipv4_addr().await?);
            let forwarding = node.forward(port, target).await?;
            println!("forwarding tailnet port {port} to {target}");
            tokio::signal::ctrl_c().await?;
            forwarding.abort();
            node.shutdown().await;
            Ok(())
        })
}
