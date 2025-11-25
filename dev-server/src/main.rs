use anyhow::{Context, Result};
use clap::Parser;
use std::net::SocketAddr;
use std::path::PathBuf;
use tracing::info;
use warp::Filter;

/// HTTPS Development Server for HyCAD Cloud Application
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Directory to serve static files from
    #[arg(short, long, default_value = "hycad-app-cloud", env = "SERVE_DIR")]
    serve_dir: PathBuf,

    /// Port to listen on
    #[arg(short, long, default_value = "3000", env = "PORT")]
    port: u16,

    /// Host address to bind to (use 0.0.0.0 for LAN access)
    #[arg(long, default_value = "0.0.0.0", env = "HOST")]
    host: String,

    /// Path to TLS certificate file
    #[arg(long, default_value = "localhost+2.pem", env = "TLS_CERT")]
    cert: PathBuf,

    /// Path to TLS private key file
    #[arg(long, default_value = "localhost+2-key.pem", env = "TLS_KEY")]
    key: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing subscriber for structured logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dev_server=info".into()),
        )
        .init();

    let args = Args::parse();

    // Validate serve directory exists
    if !args.serve_dir.exists() {
        anyhow::bail!(
            "Serve directory '{}' does not exist",
            args.serve_dir.display()
        );
    }

    info!("Starting HyCAD Development Server");
    info!("Serving directory: {}", args.serve_dir.display());

    // Parse socket address
    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .context("Failed to parse socket address")?;

    // Check if TLS certificates exist
    let use_tls = args.cert.exists() && args.key.exists();

    if use_tls {
        info!("🚀 Server listening on https://{}", addr);
        info!("📁 Serving files from: {}", args.serve_dir.display());
        info!("🔒 TLS enabled with cert: {}", args.cert.display());
        info!("Press Ctrl+C to stop the server");

        // Create static file server with SPA fallback
        let routes = warp::fs::dir(args.serve_dir.clone())
            .or(warp::fs::file(args.serve_dir.join("index.html")));

        // Start HTTPS server
        warp::serve(routes)
            .tls()
            .cert_path(&args.cert)
            .key_path(&args.key)
            .run(addr)
            .await;
    } else {
        info!("⚠️  TLS certificates not found, starting HTTP server");
        info!("🚀 Server listening on http://{}", addr);
        info!("📁 Serving files from: {}", args.serve_dir.display());
        info!("Press Ctrl+C to stop the server");

        // Create static file server with SPA fallback
        let routes = warp::fs::dir(args.serve_dir.clone())
            .or(warp::fs::file(args.serve_dir.join("index.html")));

        // Start HTTP server
        warp::serve(routes).run(addr).await;
    }

    Ok(())
}
