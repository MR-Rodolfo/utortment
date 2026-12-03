# Compila Utortment (Windows GNU) con MSYS2 MinGW y deja el programa listo en dist\Utortment
# Uso (desde la raiz del proyecto, donde esta Cargo.toml):
#   powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1

Set-Location (Split-Path $PSScriptRoot -Parent)

# Rust y el compilador GCC nuevo (MSYS2). Si tu MSYS2 esta en otra ruta, cambiala aqui.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:PATH = "$cargoHome\bin;C:\msys64\mingw64\bin;" + $env:PATH
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "gcc"

Write-Host "--- Versiones ---" -ForegroundColor Cyan
gcc --version | Select-Object -First 1
cargo --version

rustup target add x86_64-pc-windows-gnu

Write-Host "--- Compilando (la primera vez tarda) ---" -ForegroundColor Cyan
cargo build --release --target x86_64-pc-windows-gnu

if ($LASTEXITCODE -ne 0) {
    Write-Host ""
    Write-Host "ERROR: no compilo. Copia el texto de arriba (desde el primer 'error')." -ForegroundColor Red
    exit 1
}

$out = Join-Path (Get-Location) "target\x86_64-pc-windows-gnu\release"
$exe = Join-Path $out "utortment.exe"

# En el toolchain GNU el programa necesita WebView2Loader.dll junto al .exe.
# Esa DLL viene dentro de las librerias que descargo cargo; se busca y se copia.
$dll = $null
$candidatos = @(
    "$cargoHome\registry\src\*\webview2-com-sys-*\x64\WebView2Loader.dll",
    "$out\build\webview2-com-sys-*\out\x64\WebView2Loader.dll"
)
foreach ($c in $candidatos) {
    $f = Get-ChildItem $c -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
    if ($f) { $dll = $f; break }
}
if (-not $dll) {
    Write-Host "AVISO: no encontre WebView2Loader.dll. Buscala en $cargoHome\registry\src y copiala junto al .exe, o el programa no abrira." -ForegroundColor Yellow
}

$dist = Join-Path (Get-Location) "dist\Utortment"
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $exe $dist -Force
if ($dll) {
    Copy-Item $dll.FullName (Join-Path $dist "WebView2Loader.dll") -Force
    Copy-Item $dll.FullName (Join-Path $out "WebView2Loader.dll") -Force
}

Write-Host ""
Write-Host "LISTO: $dist\utortment.exe" -ForegroundColor Green
Write-Host "Para llevarlo a otro PC copia la carpeta completa (el .exe y WebView2Loader.dll juntos)." -ForegroundColor Green
explorer.exe $dist
