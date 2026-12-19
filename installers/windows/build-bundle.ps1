# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Windows release folder, ZIP and .sha256 file: CLI + Flutter GUI bundle together.
#
# Usage (from anywhere in the repo):
#   powershell -ExecutionPolicy Bypass -File installers\windows\build-bundle.ps1 [-SkipCargo] [-GuiBundle DIR] [-OutDir DIR]
#
# The GUI must be built first with `cd gui; flutter build windows --release`.
param(
    [switch]$SkipCargo,
    [string]$GuiBundle = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $GuiBundle) { $GuiBundle = Join-Path $Root "gui\build\windows\x64\runner\Release" }
if (-not $OutDir) { $OutDir = Join-Path $Root "dist\windows" }
$Name = "pocketdroid-windows-x64"

if (-not $SkipCargo) {
    Write-Host "==> Building the pocketdroid CLI (release)"
    Push-Location $Root
    try {
        & cargo build --release -p pocketdroid-cli --bin pocketdroid
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }
}

$Cli = Join-Path $Root "target\release\pocketdroid.exe"
if (-not (Test-Path $Cli)) { throw "Missing $Cli. Build it first with: cargo build --release -p pocketdroid-cli" }
if (-not (Test-Path (Join-Path $GuiBundle "pocketdroid_gui.exe"))) {
    throw "Missing GUI bundle at $GuiBundle. Build it first: cd gui; flutter build windows --release"
}

$Stage = Join-Path ([System.IO.Path]::GetTempPath()) ("pd-bundle-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $Stage | Out-Null
try {
    $App = Join-Path $Stage $Name
    New-Item -ItemType Directory -Path $App | Out-Null
    Copy-Item -Path (Join-Path $GuiBundle "*") -Destination $App -Recurse -Force
    Copy-Item -Path $Cli -Destination (Join-Path $App "pocketdroid.exe") -Force
    Copy-Item -Path (Join-Path $Root "LICENSE") -Destination $App -Force
    Copy-Item -Path (Join-Path $Root "README.md") -Destination $App -Force

    if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Path $OutDir -Force | Out-Null }
    # Plain app folder for the Inno Setup script (pocketdroid.iss).
    $AppOut = Join-Path $OutDir "app"
    if (Test-Path $AppOut) { Remove-Item $AppOut -Recurse -Force }
    Copy-Item -Path $App -Destination $AppOut -Recurse -Force
    $Zip = Join-Path $OutDir "$Name.zip"
    if (Test-Path $Zip) { Remove-Item $Zip -Force }
    if (Test-Path "$Zip.sha256") { Remove-Item "$Zip.sha256" -Force }
    Compress-Archive -Path $App -DestinationPath $Zip -CompressionLevel Optimal
    $Hash = (Get-FileHash -Path $Zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -Path "$Zip.sha256" -Value "$Hash  $Name.zip" -Encoding ASCII
    Write-Host "==> Built $Zip"
    Write-Host "$Hash  $Name.zip"
} finally {
    if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
}
