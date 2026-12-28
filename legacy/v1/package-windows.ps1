$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$releasePath = Join-Path $projectRoot 'target/release'
$distPath = Join-Path $projectRoot 'dist'
$bundlePath = Join-Path $distPath 'bleoverip-windows-x64'
New-Item -ItemType Directory -Force -Path $bundlePath | Out-Null
foreach ($binaryName in @('bleoverip.exe', 'bleoverip-desktop.exe')) {
    $sourcePath = Join-Path $releasePath $binaryName
    if (-not (Test-Path -LiteralPath $sourcePath)) { throw "Build missing: $sourcePath" }
    Copy-Item -LiteralPath $sourcePath -Destination $bundlePath -Force
}
Copy-Item -LiteralPath (Join-Path $projectRoot 'LICENSE') -Destination $bundlePath -Force
Copy-Item -LiteralPath (Join-Path $projectRoot 'README.md') -Destination $bundlePath -Force
Copy-Item -LiteralPath (Join-Path $projectRoot 'docs/windows.md') -Destination (Join-Path $bundlePath 'WINDOWS-SETUP.md') -Force
Copy-Item -LiteralPath (Join-Path $projectRoot 'docs') -Destination $bundlePath -Recurse -Force
$manifest = Get-ChildItem -LiteralPath $bundlePath -File -Recurse | Where-Object Name -ne 'SHA256SUMS.txt' | Sort-Object FullName | ForEach-Object {
    $hash = Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256
    $relativePath = $_.FullName.Substring($bundlePath.Length + 1).Replace('\', '/')
    "$($hash.Hash.ToLowerInvariant())  $relativePath"
}
$manifest | Set-Content -LiteralPath (Join-Path $bundlePath 'SHA256SUMS.txt') -Encoding ascii
$zipPath = Join-Path $distPath 'bleoverip-windows-x64.zip'
Compress-Archive -Path (Join-Path $bundlePath '*') -DestinationPath $zipPath -Force
Get-FileHash -LiteralPath $zipPath -Algorithm SHA256 | Format-List
Write-Output "Portable release: $zipPath"
