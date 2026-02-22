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
    #[arg(long, default_value = "localhost+3.pem", env = "TLS_CERT")]
    cert: PathBuf,

    /// Path to TLS private key file
    #[arg(long, default_value = "localhost+3-key.pem", env = "TLS_KEY")]
    key: PathBuf,

    /// COOP header value
    #[arg(long, default_value = "same-origin", env = "HYCAD_COOP")]
    coop: String,

    /// COEP header value
    #[arg(long, default_value = "require-corp", env = "HYCAD_COEP")]
    coep: String,

    /// CORP header value
    #[arg(long, default_value = "cross-origin", env = "HYCAD_CORP")]
    corp: String,

    /// CSP header value
    #[arg(
        long,
        default_value = "default-src 'self' blob: data:; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self' https: http: ws: wss:; worker-src 'self' blob:",
        env = "HYCAD_CSP"
    )]
    csp: String,

    /// Optional CSP report-only header value
    #[arg(long, env = "HYCAD_CSP_REPORT_ONLY")]
    csp_report_only: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dev_server=info".into()),
        )
        .init();

    let args = Args::parse();

    if !args.serve_dir.exists() {
        anyhow::bail!(
            "Serve directory '{}' does not exist",
            args.serve_dir.display()
        );
    }

    info!("Starting HyCAD Development Server");
    info!("Serving directory: {}", args.serve_dir.display());

    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .context("Failed to parse socket address")?;

    let use_tls = args.cert.exists() && args.key.exists();

    let base_routes = warp::fs::dir(args.serve_dir.clone())
        .or(warp::fs::file(args.serve_dir.join("index.html")))
        .with(warp::reply::with::header(
            "Cross-Origin-Opener-Policy",
            args.coop.clone(),
        ))
        .with(warp::reply::with::header(
            "Cross-Origin-Embedder-Policy",
            args.coep.clone(),
        ))
        .with(warp::reply::with::header(
            "Cross-Origin-Resource-Policy",
            args.corp.clone(),
        ))
        .with(warp::reply::with::header(
            "Content-Security-Policy",
            args.csp.clone(),
        ))
        .boxed();

    let routes = if let Some(csp_report_only) = args.csp_report_only.clone() {
        base_routes
            .with(warp::reply::with::header(
                "Content-Security-Policy-Report-Only",
                csp_report_only,
            ))
            .boxed()
    } else {
        base_routes
    };

    info!("Security headers enabled");
    info!("COOP: {}", args.coop);
    info!("COEP: {}", args.coep);
    info!("CORP: {}", args.corp);
    info!("CSP: {}", args.csp);
    if let Some(csp_report_only) = args.csp_report_only {
        info!("CSP-Report-Only: {}", csp_report_only);
    }

    if use_tls {
        info!("🚀 Server listening on https://{}", addr);
        info!("📁 Serving files from: {}", args.serve_dir.display());
        info!("🔒 TLS enabled with cert: {}", args.cert.display());
        info!("Press Ctrl+C to stop the server");

        warp::serve(routes)
            .tls()
            .cert_path(&args.cert)
            .key_path(&args.key)
            .run(addr)
            .await;
    } else {
        info!("⚠️ TLS certificates not found, starting HTTP server");
        info!("🚀 Server listening on http://{}", addr);
        info!("📁 Serving files from: {}", args.serve_dir.display());
        info!("Press Ctrl+C to stop the server");

        warp::serve(routes).run(addr).await;
    }

    Ok(())
}
