# Start HyCAD Development Server
# Usage: .\start-dev-server.ps1 [port] [host]

param(
    [int]$Port = 3000,
    [string]$Host = "0.0.0.0"
)

Write-Host "Starting HyCAD Development Server..." -ForegroundColor Green
Write-Host "Host: $Host" -ForegroundColor Cyan
Write-Host "Port: $Port" -ForegroundColor Cyan
Write-Host ""

cargo run -p dev-server -- --host $Host --port $Port
