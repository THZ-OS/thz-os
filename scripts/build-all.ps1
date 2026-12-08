# Unified portable build script for THZ-BSD (WASM + UEFI + Bootable ISO & USB Image)
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    # Ensure Rust targets are installed
    $installed = rustup target list --installed
    if ($installed -notcontains "wasm32-unknown-unknown") {
        Write-Host "Installing wasm32-unknown-unknown target..." -ForegroundColor Yellow
        rustup target add wasm32-unknown-unknown
        if ($LASTEXITCODE -ne 0) { throw "Failed to add wasm32-unknown-unknown" }
    }
    if ($installed -notcontains "x86_64-unknown-uefi") {
        Write-Host "Installing x86_64-unknown-uefi target..." -ForegroundColor Yellow
        rustup target add x86_64-unknown-uefi
        if ($LASTEXITCODE -ne 0) { throw "Failed to add x86_64-unknown-uefi" }
    }

    # 1. Build Browser WASM OS
    & (Join-Path $PSScriptRoot "build-wasm.ps1")
    if ($LASTEXITCODE -ne 0) { throw "WASM build failed" }

    # 2. Build Bare-Metal UEFI OS
    Write-Host "Building THZ-BSD UEFI (x86_64-unknown-uefi release)..." -ForegroundColor Cyan
    $uefiManifest = Join-Path $RepoRoot "crates\thz-uefi\Cargo.toml"
    cargo build --release --target x86_64-unknown-uefi --manifest-path $uefiManifest
    if ($LASTEXITCODE -ne 0) { throw "UEFI build failed with exit code $LASTEXITCODE" }

    $efiPath = Join-Path $RepoRoot "crates\thz-uefi\target\x86_64-unknown-uefi\release\thz-uefi.efi"
    $distDir = Join-Path $RepoRoot "dist"

    # 3. Build Bootable ISO-9660 (El Torito) & GPT USB Disk Image
    Write-Host "Generating bootable ISO and GPT USB image..." -ForegroundColor Cyan
    cargo run --release -p thz-mkimage -- --efi $efiPath --out-dir $distDir
    if ($LASTEXITCODE -ne 0) { throw "thz-mkimage failed with exit code $LASTEXITCODE" }

    Write-Host "All THZ-BSD artifacts built successfully in $distDir" -ForegroundColor Green
}
finally {
    Pop-Location
}
