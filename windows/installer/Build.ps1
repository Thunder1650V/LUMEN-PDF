param([string]$Compiler = 'ISCC.exe')
$ErrorActionPreference = 'Stop'
$prior = $env:LUMEN_PAYLOAD
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
    $target = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).target_directory
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $dir = (New-Item -ItemType Directory -Force "artifacts/v$version").FullName
    $stage = (New-Item -ItemType Directory -Force "$dir/portable").FullName
    $cache = (New-Item -ItemType Directory -Force "$target/setup").FullName
    cargo build --release --locked --bin LumenPDF
    if ($LASTEXITCODE -ne 0) { throw 'Viewer build failed' }
    Copy-Item -LiteralPath "$target/release/LumenPDF.exe",'pdfium/bin/pdfium.dll','assets/Welcome.pdf','LICENSE','README.md','TESTING.md' -Destination $stage
    Copy-Item -LiteralPath licenses -Recurse -Destination $stage -Force
    New-Item -ItemType Directory -Force "$stage/licenses/pdfium" | Out-Null
    Copy-Item -Path 'pdfium/licenses/*' -Recurse -Destination "$stage/licenses/pdfium" -Force
    Copy-Item -LiteralPath pdfium/LICENSE -Destination "$stage/licenses/PDFium.txt"
    & $Compiler /Q "/O$cache" "/DPortableDir=$stage" installer/Lumen.iss
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
    $env:LUMEN_PAYLOAD = "$cache/LumenPayload.exe"
    cargo build --release --locked --bin LumenSetup --features installer
    if ($LASTEXITCODE -ne 0) { throw 'Setup interface build failed' }
    Copy-Item -LiteralPath "$target/release/LumenSetup.exe" -Destination "$dir/LumenPDF-Setup-win-x64.exe"
} finally {
    $env:LUMEN_PAYLOAD = $prior
    Pop-Location
}
