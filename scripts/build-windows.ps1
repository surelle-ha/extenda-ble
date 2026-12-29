$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
pnpm ui:build
if ($LASTEXITCODE) { throw 'UI build failed' }
cargo build --release --locked -p extenda-cli
if ($LASTEXITCODE) { throw 'CLI build failed' }
Push-Location apps/tauri
try {
    pnpm exec tauri build --no-bundle
    if ($LASTEXITCODE) { throw 'Tauri build failed' }
} finally { Pop-Location }
$destination = Join-Path $PWD 'dist/v3/windows'
New-Item -ItemType Directory -Force -Path $destination | Out-Null
Copy-Item -LiteralPath 'target/release/extenda.exe','target/release/extenda-cli.exe',README.md,LICENSE -Destination $destination -Force
Copy-Item -LiteralPath 'apps/ui/app/components/VUE-BITS-LICENSE.md' -Destination $destination -Force
Get-ChildItem -LiteralPath $destination -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
    "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
} | Set-Content -LiteralPath (Join-Path $destination 'SHA256SUMS.txt') -Encoding ascii
Compress-Archive -Path (Join-Path $destination '*') -DestinationPath 'dist/v3/extenda-windows-x64.zip' -Force
