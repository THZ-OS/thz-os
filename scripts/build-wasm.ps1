# Portable build script for THZ-BSD WebAssembly image
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    Write-Host "Building THZ-BSD (wasm32-unknown-unknown release)..." -ForegroundColor Cyan
    cargo build --release --target wasm32-unknown-unknown -p thz-wasm
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $WasmSrc = Join-Path $RepoRoot "target\wasm32-unknown-unknown\release\thz_wasm.wasm"
    $PublicDir = Join-Path $RepoRoot "web\public"
    if (-not (Test-Path $PublicDir)) {
        New-Item -ItemType Directory -Path $PublicDir -Force | Out-Null
    }
    $WasmDst = Join-Path $PublicDir "thz_wasm.wasm"
    Copy-Item -Path $WasmSrc -Destination $WasmDst -Force

    $SizeKb = [math]::Round((Get-Item $WasmDst).Length / 1024, 1)
    Write-Host "Built $WasmDst ($SizeKb KB)" -ForegroundColor Green
}
finally {
    Pop-Location
}
