# Start HyCAD Development Server
# Usage: .\start-dev-server.ps1 [port] [host]

param(
    [int]$Port = 3000,
    [string]$Host = "0.0.0.0"
)

$entry = if ($env:HYCAD_FRONTEND_ENTRY) { $env:HYCAD_FRONTEND_ENTRY } else { "unified" }
$serveDir = if ($entry -eq "unified") { "apps/hycad-web-ui/out" } else { "hycad-app-cloud" }

Write-Host "Starting HyCAD Development Server..." -ForegroundColor Green
Write-Host "Host: $Host" -ForegroundColor Cyan
Write-Host "Port: $Port" -ForegroundColor Cyan
Write-Host "Entry: $entry" -ForegroundColor Cyan
Write-Host "Serve dir: $serveDir" -ForegroundColor Cyan
Write-Host ""

$env:SERVE_DIR = $serveDir
cargo run -p dev-server -- --host $Host --port $Port
