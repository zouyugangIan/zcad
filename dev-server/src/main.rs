use anyhow::{Context, Result};
use axum::{routing::get_service, Router};
use axum_server::tls_rustls::RustlsConfig;
use clap::Parser;
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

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

    /// Host address to bind to
    #[arg(long, default_value = "127.0.0.1", env = "HOST")]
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
                .unwrap_or_else(|_| "dev_server=info,tower_http=debug".into()),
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

    info!("Starting HyCAD HTTPS Development Server");
    info!("Serving directory: {}", args.serve_dir.display());

    // Build the application router
    let app = build_app(&args.serve_dir)?;

    // Load TLS configuration
    let tls_config = load_tls_config(&args.cert, &args.key).await?;

    // Parse socket address
    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .context("Failed to parse socket address")?;

    info!("🚀 Server listening on https://{}", addr);
    info!("📁 Serving files from: {}", args.serve_dir.display());
    info!("🔒 TLS enabled with cert: {}", args.cert.display());
    info!("Press Ctrl+C to stop the server");

    // Start the server with graceful shutdown
    let server = axum_server::bind_rustls(addr, tls_config)
        .serve(app.into_make_service());

    // Handle graceful shutdown
    tokio::select! {
        result = server => {
            result.context("Server error")?;
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Received shutdown signal, stopping server...");
        }
    }

    info!("Server stopped gracefully");
    Ok(())
}

/// Build the Axum application with all routes and middleware
fn build_app(serve_dir: &PathBuf) -> Result<Router> {
    // Create fallback to index.html for SPA routing
    let index_path = serve_dir.join("index.html");
    
    let serve_dir_service = ServeDir::new(serve_dir)
        .not_found_service(get_service(ServeDir::new(index_path)));

    let app = Router::new()
        .fallback_service(serve_dir_service)
        .layer(TraceLayer::new_for_http());

    Ok(app)
}

/// Load TLS configuration from certificate and key files
async fn load_tls_config(cert_path: &PathBuf, key_path: &PathBuf) -> Result<RustlsConfig> {
    // Check if certificate files exist
    if !cert_path.exists() {
        warn!("Certificate file not found: {}", cert_path.display());
        print_cert_generation_help();
        anyhow::bail!("TLS certificate file not found");
    }

    if !key_path.exists() {
        warn!("Private key file not found: {}", key_path.display());
        print_cert_generation_help();
        anyhow::bail!("TLS private key file not found");
    }

    RustlsConfig::from_pem_file(cert_path, key_path)
        .await
        .context("Failed to load TLS certificate and key")
}

/// Print helpful instructions for generating TLS certificates
fn print_cert_generation_help() {
    eprintln!("\n📋 To generate local TLS certificates, you have several options:\n");
    eprintln!("Option 1 - Using mkcert (recommended):");
    eprintln!("  1. Install mkcert: https://github.com/FiloSottile/mkcert");
    eprintln!("  2. Run: mkcert -install");
    eprintln!("  3. Run: mkcert localhost 127.0.0.1 ::1");
    eprintln!("  4. Rename files to match expected names or use --cert and --key flags\n");
    eprintln!("Option 2 - Using OpenSSL:");
    eprintln!("  openssl req -x509 -newkey rsa:4096 -nodes \\");
    eprintln!("    -keyout localhost+2-key.pem -out localhost+2.pem \\");
    eprintln!("    -days 365 -subj '/CN=localhost'\n");
}
