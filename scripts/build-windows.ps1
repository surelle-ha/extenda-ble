param([switch]$PackageOnly)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
if (!$PackageOnly) {
    pnpm ui:build
    if ($LASTEXITCODE) { throw 'UI build failed' }
    cargo build --release --locked -p extenda-cli
    if ($LASTEXITCODE) { throw 'CLI build failed' }
    Push-Location apps/tauri
    try {
        pnpm exec tauri build --no-bundle
        if ($LASTEXITCODE) { throw 'Tauri build failed' }
    } finally { Pop-Location }
}
$version = (Get-Content -LiteralPath 'apps/tauri/tauri.conf.json' -Raw | ConvertFrom-Json).version
if ($PackageOnly) {
    $productVersion = (Get-Item -LiteralPath 'target/release/extenda-ble.exe').VersionInfo.ProductVersion
    $cliVersion = & './target/release/extenda-ble-cli.exe' --version
    if (!$productVersion.StartsWith($version) -or $cliVersion -notmatch ([regex]::Escape($version))) { throw 'Build the current application version before packaging' }
}
$destination = Join-Path $PWD "dist/v3/windows/$version"
New-Item -ItemType Directory -Force -Path $destination | Out-Null
Copy-Item -LiteralPath 'target/release/extenda-ble.exe','target/release/extenda-ble-cli.exe',README.md,LICENSE -Destination $destination -Force
Copy-Item -LiteralPath 'apps/ui/app/components/VUE-BITS-LICENSE.md' -Destination $destination -Force
$docRoot = Join-Path $PWD 'docs'
$documents = @(Get-ChildItem -LiteralPath $docRoot -Recurse -File | Where-Object Extension -in '.md','.png','.svg','.webp')
foreach ($document in $documents) {
    $relative = $document.FullName.Substring($docRoot.Length + 1)
    $target = Join-Path $destination "docs/$relative"
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target) | Out-Null
    Copy-Item -LiteralPath $document.FullName -Destination $target -Force
}
$rootFiles = @('extenda-ble.exe','extenda-ble-cli.exe','README.md','LICENSE','VUE-BITS-LICENSE.md')
$packagePaths = @($rootFiles | ForEach-Object { Join-Path $destination $_ })
$packagePaths += @($documents | ForEach-Object { Join-Path $destination ('docs/' + $_.FullName.Substring($docRoot.Length + 1)) })
$packagePaths | ForEach-Object {
    $relative = $_.Substring($destination.Length + 1).Replace('\','/')
    "$((Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant())  $relative"
} | Set-Content -LiteralPath (Join-Path $destination 'SHA256SUMS.txt') -Encoding ascii
# Compress the directory contents so docs retain their subdirectory structure.
Compress-Archive -Path (Join-Path $destination '*') -DestinationPath 'dist/v3/extenda-ble-windows-x64.zip' -Force
