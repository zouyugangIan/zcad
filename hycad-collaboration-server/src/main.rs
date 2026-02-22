//! Hy-CAD Collaboration Server
//!
//! Real-time collaboration server for Hy-CAD using WebSocket and CRDT.

mod room;
mod server;

use clap::Parser;
use std::net::SocketAddr;
use tracing::{Level, info};
use tracing_subscriber::FmtSubscriber;

/// Hy-CAD Collaboration Server
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Host address to bind to
    #[arg(short = 'H', long, default_value = "0.0.0.0")]
    host: String,

    /// Port to listen on
    #[arg(short, long, default_value_t = 8080)]
    port: u16,

    /// Room timeout in seconds (cleanup inactive rooms)
    #[arg(long, default_value_t = 3600)]
    room_timeout: u64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let args = Args::parse();
    let addr: SocketAddr = format!("{}:{}", args.host, args.port).parse()?;

    info!("Starting Hy-CAD Collaboration Server on {}", addr);

    let config = server::ServerConfig {
        addr,
        room_timeout_secs: args.room_timeout,
    };

    server::run_server(config).await?;

    Ok(())
}
