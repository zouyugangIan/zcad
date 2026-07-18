//! Hy-CAD Collaboration Server
//!
//! Real-time collaboration server for Hy-CAD using WebSocket and CRDT.

mod room;
mod server;

use clap::Parser;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::{Level, info, warn};
use tracing_subscriber::FmtSubscriber;

/// Hy-CAD Collaboration Server
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Host address to bind to
    #[arg(short = 'H', long, default_value = "127.0.0.1")]
    host: String,

    /// Port to listen on
    #[arg(short, long, default_value_t = 8080)]
    port: u16,

    /// Room timeout in seconds (cleanup inactive rooms)
    #[arg(long, default_value_t = 3600)]
    room_timeout: u64,

    /// Shared token required by JoinRoom (or HYCAD_COLLAB_AUTH_TOKEN)
    #[arg(long, env = "HYCAD_COLLAB_AUTH_TOKEN", hide_env_values = true)]
    auth_token: Option<String>,

    /// Explicitly allow a non-loopback listener without authentication
    #[arg(long, default_value_t = false)]
    allow_unauthenticated_remote: bool,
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
    let auth_token = args
        .auth_token
        .filter(|token| !token.is_empty())
        .map(Arc::<str>::from);

    if !addr.ip().is_loopback() && auth_token.is_none() {
        if !args.allow_unauthenticated_remote {
            return Err("refusing unauthenticated non-loopback listener; set \
                HYCAD_COLLAB_AUTH_TOKEN or pass --allow-unauthenticated-remote"
                .into());
        }
        warn!("Starting an unauthenticated collaboration listener on a non-loopback address");
    }

    info!("Starting Hy-CAD Collaboration Server on {}", addr);

    let config = server::ServerConfig {
        addr,
        room_timeout_secs: args.room_timeout,
        auth_token,
    };

    server::run_server(config).await?;

    Ok(())
}
