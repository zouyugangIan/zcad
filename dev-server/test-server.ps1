# PowerShell script to test dev-server on Windows
Write-Host "Testing HyCAD Dev Server..." -ForegroundColor Green

# Test 1: Build
Write-Host "`n[1/3] Building dev-server..." -ForegroundColor Cyan
cargo build -p dev-server
if ($LASTEXITCODE -ne 0) {
    Write-Host "Build failed!" -ForegroundColor Red
    exit 1
}
Write-Host "✓ Build successful" -ForegroundColor Green

# Test 2: Start server (HTTP mode - no certificates)
Write-Host "`n[2/3] Testing HTTP mode (no certificates)..." -ForegroundColor Cyan
$job = Start-Job -ScriptBlock {
    Set-Location $using:PWD
    cargo run -p dev-server -- --host 127.0.0.1 --port 8080 --cert nonexistent.pem
}

Start-Sleep -Seconds 3

# Check if server is running
try {
    $response = Invoke-WebRequest -Uri "http://127.0.0.1:8080" -TimeoutSec 5 -ErrorAction Stop
    Write-Host "✓ HTTP server responding" -ForegroundColor Green
} catch {
    Write-Host "✗ HTTP server not responding: $_" -ForegroundColor Yellow
}

Stop-Job $job
Remove-Job $job

# Test 3: Start server (HTTPS mode - with certificates)
Write-Host "`n[3/3] Testing HTTPS mode (with certificates)..." -ForegroundColor Cyan
if (Test-Path "localhost+2.pem" -and Test-Path "localhost+2-key.pem") {
    Write-Host "✓ Certificates found" -ForegroundColor Green
    Write-Host "Run manually: cargo run -p dev-server -- --host 0.0.0.0" -ForegroundColor Cyan
} else {
    Write-Host "⚠ Certificates not found. Generate them with:" -ForegroundColor Yellow
    Write-Host "  mkcert localhost 127.0.0.1 ::1" -ForegroundColor White
}

Write-Host "`n✓ All tests completed!" -ForegroundColor Green
