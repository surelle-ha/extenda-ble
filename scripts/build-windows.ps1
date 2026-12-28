$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
pnpm ui:build
if ($LASTEXITCODE) { throw 'UI build failed' }
cargo build --release --locked -p extenda-server -p extenda-client
if ($LASTEXITCODE) { throw 'CLI build failed' }
foreach ($roleName in @('server', 'client')) {
    $destination = Join-Path (Get-Location) "dist/v2/windows/$roleName"
    New-Item -ItemType Directory -Force $destination | Out-Null
    Push-Location apps/tauri
    try {
        if ($roleName -eq 'server') { pnpm exec tauri build --no-bundle --features server --config server.conf.json }
        else { pnpm exec tauri build --no-bundle }
        if ($LASTEXITCODE) { throw "Tauri $roleName build failed" }
    } finally { Pop-Location }
    Copy-Item -LiteralPath "target/release/extenda-$roleName-ui.exe" -Destination (Join-Path $destination "extenda-$roleName.exe") -Force
    Copy-Item -LiteralPath "target/release/extenda-$roleName.exe" -Destination (Join-Path $destination "extenda-$roleName-cli.exe") -Force
    Copy-Item -LiteralPath README.md,LICENSE -Destination $destination -Force
    Copy-Item -LiteralPath apps/ui/app/components/VUE-BITS-LICENSE.md -Destination $destination -Force
    Get-ChildItem -LiteralPath $destination -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
        "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content -LiteralPath (Join-Path $destination 'SHA256SUMS.txt') -Encoding ascii
    Compress-Archive -Path (Join-Path $destination '*') -DestinationPath "dist/v2/extenda-$roleName-windows-x64.zip" -Force
}
