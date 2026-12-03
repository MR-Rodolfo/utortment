# Rust / MSYS2 MinGW64 build for Utortment.
# Run from any directory with:
# powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\msys64\mingw64\bin;" + $env:PATH
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "gcc"

Write-Host "--- Toolchain ---" -ForegroundColor Cyan
gcc --version | Select-Object -First 1
cargo --version
rustup target add x86_64-pc-windows-gnu

Write-Host "--- Building Utortment (Windows GNU) ---" -ForegroundColor Cyan
cargo build --release --target x86_64-pc-windows-gnu
if ($LASTEXITCODE -ne 0) {
    Write-Host "ERROR: build failed. Check the first compiler error above." -ForegroundColor Red
    exit 1
}

$exe = Join-Path (Get-Location) "target\x86_64-pc-windows-gnu\release\utortment.exe"
Write-Host "Built: $exe" -ForegroundColor Green
explorer.exe (Split-Path $exe)
