# SPDX-License-Identifier: GPL-3.0-or-later
# Pocketdroid Windows installer (GUI + CLI + QEMU setup).
#
# One click: double-click install.cmd, or from this folder run:
#   powershell -NoProfile -ExecutionPolicy Bypass -File installers\windows\install.ps1
#
# Options:
#   -From <file-or-url>   install this release ZIP instead of the latest GitHub release
#   -InstallDir <dir>     install folder (default: %LOCALAPPDATA%\Programs\Pocketdroid)
#   -NoQemu               do not install QEMU when it is missing
#   -Shortcuts            add a Start Menu shortcut (off by default, D-015)
#   -NoPath               do not add the install folder to your user PATH
#   -NoLaunch             do not start the Pocketdroid app at the end
#   -Uninstall            remove Pocketdroid (keeps your Android data unless -Purge)
#   -Purge                with -Uninstall: also delete the default Pocketdroid data folder
#
# The ZIP is checked against its SHA-256 checksum before anything is installed.
# Everything goes into the current user's folders; QEMU itself is installed with winget and
# may ask for administrator permission.
param(
    [string]$From = "",
    [string]$InstallDir = "",
    [switch]$NoQemu,
    [switch]$Shortcuts,
    [switch]$NoPath,
    [switch]$NoLaunch,
    [switch]$Uninstall,
    [switch]$Purge
)

$ErrorActionPreference = "Stop"
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}

$ReleaseBase = "https://github.com/GoboVR/pocketdroid/releases/latest/download"
$ArchiveName = "pocketdroid-windows-x64.zip"
if (-not $InstallDir) { $InstallDir = Join-Path $env:LOCALAPPDATA "Programs\Pocketdroid" }
$DataDir = Join-Path $env:LOCALAPPDATA "Pocketdroid"
$StartMenuLnk = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Pocketdroid.lnk"

function Say([string]$Text) { Write-Host $Text }
function Warn([string]$Text) { Write-Host "Note: $Text" -ForegroundColor Yellow }
function Die([string]$Text) { [Console]::Error.WriteLine("Error: $Text"); exit 1 }

function Remove-UserPathEntry([string]$Dir) {
    $path = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $path) { return }
    $parts = $path -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ne $Dir.TrimEnd('\')) }
    [Environment]::SetEnvironmentVariable("Path", ($parts -join ';'), "User")
}

function Add-UserPathEntry([string]$Dir) {
    $path = [Environment]::GetEnvironmentVariable("Path", "User")
    $parts = @()
    if ($path) { $parts = $path -split ';' | Where-Object { $_ } }
    if ($parts -notcontains $Dir) {
        $new = (@($parts) + $Dir) -join ';'
        [Environment]::SetEnvironmentVariable("Path", $new, "User")
    }
    if (($env:Path -split ';') -notcontains $Dir) { $env:Path = "$Dir;$env:Path" }
}

function Test-PocketdroidRunning {
    $p = Get-Process -Name "pocketdroid_gui" -ErrorAction SilentlyContinue
    return [bool]$p
}

if ($Uninstall) {
    if (Test-PocketdroidRunning) { Die "Pocketdroid is open. Close it and run the uninstall again." }
    Say "Removing Pocketdroid..."
    if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
    if (Test-Path $StartMenuLnk) { Remove-Item $StartMenuLnk -Force }
    Remove-UserPathEntry $InstallDir
    if ($Purge) {
        if (Test-Path $DataDir) { Remove-Item $DataDir -Recurse -Force }
        Say "Removed the Pocketdroid data folder ($DataDir)."
    } else {
        Say "Kept your Android data in $DataDir (use -Purge to delete it too)."
    }
    Say "Pocketdroid was removed."
    exit 0
}

$Temp = Join-Path ([System.IO.Path]::GetTempPath()) ("pocketdroid-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    function Get-RemoteFile([string]$Url, [string]$Dest) {
        if ($Url -notmatch '^https://') { Die "Refusing to download over plain http: $Url" }
        try {
            Invoke-WebRequest -Uri $Url -OutFile $Dest -UseBasicParsing
        } catch {
            Die "Could not download $Url ($($_.Exception.Message))"
        }
    }

    $Archive = Join-Path $Temp $ArchiveName
    if ($From) {
        if ($From -match '^https?://') {
            $ShaUrl = "$From.sha256"
            if ($ShaUrl -notmatch '^https://') { Die "Refusing to download over plain http: $ShaUrl" }
            Say "Downloading Pocketdroid..."
            Get-RemoteFile $From $Archive
            $ShaFile = Join-Path $Temp "archive.sha256"
            Get-RemoteFile $ShaUrl $ShaFile
        } else {
            if (-not (Test-Path $From)) { Die "The archive does not exist: $From" }
            $Archive = (Resolve-Path $From).Path
            $ShaFile = "$Archive.sha256"
            if (-not (Test-Path $ShaFile)) { Die "Missing checksum file: $ShaFile" }
        }
    } else {
        Say "Downloading Pocketdroid..."
        Get-RemoteFile "$ReleaseBase/$ArchiveName" $Archive
        $ShaFile = Join-Path $Temp "archive.sha256"
        Get-RemoteFile "$ReleaseBase/$ArchiveName.sha256" $ShaFile
    }

    $line = (Get-Content -Path $ShaFile -TotalCount 1)
    if (-not $line) { Die "The checksum file is empty or damaged." }
    $Expected = ($line.Trim() -split '\s+')[0].ToLowerInvariant()
    if ($Expected -notmatch '^[0-9a-f]{64}$') { Die "The checksum file is damaged." }
    $Actual = (Get-FileHash -Path $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($Actual -ne $Expected) { Die "The download does not match its checksum. Nothing was installed. Try again." }

    if (Test-PocketdroidRunning) { Die "Pocketdroid is open. Close it and run the installer again." }

    Say "Unpacking..."
    $Unpack = Join-Path $Temp "unpack"
    Expand-Archive -Path $Archive -DestinationPath $Unpack -Force
    $Top = Get-ChildItem -Path $Unpack -Directory | Select-Object -First 1
    if (-not $Top) { Die "The archive has no top folder." }
    $TopPath = $Top.FullName
    if (-not (Test-Path (Join-Path $TopPath "pocketdroid.exe")) -or -not (Test-Path (Join-Path $TopPath "pocketdroid_gui.exe"))) {
        Die "The archive does not contain Pocketdroid."
    }

    Say "Installing Pocketdroid to $InstallDir..."
    $Parent = Split-Path -Parent $InstallDir
    if ($Parent -and -not (Test-Path $Parent)) { New-Item -ItemType Directory -Path $Parent -Force | Out-Null }
    $Stage = Join-Path $Parent (".pocketdroid-stage-" + [guid]::NewGuid().ToString("N"))
    Copy-Item -Path $TopPath -Destination $Stage -Recurse -Force
    if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
    Move-Item -Path $Stage -Destination $InstallDir
    if (-not $NoPath) { Add-UserPathEntry $InstallDir }

    if ($Shortcuts) {
        $shell = New-Object -ComObject WScript.Shell
        $lnk = $shell.CreateShortcut($StartMenuLnk)
        $lnk.TargetPath = Join-Path $InstallDir "pocketdroid_gui.exe"
        $lnk.WorkingDirectory = $InstallDir
        $lnk.Description = "Pocketdroid"
        $lnk.Save()
        Say "Added a Start Menu shortcut."
    }

    $version = "Pocketdroid"
    try { $version = (& (Join-Path $InstallDir "pocketdroid.exe") --version 2>$null | Select-Object -First 1) } catch {}
    Say "Installed $version."

    # QEMU check
    function Find-Qemu {
        $candidates = @((Join-Path $env:ProgramFiles "qemu\qemu-system-x86_64.exe"))
        if (${env:ProgramFiles(x86)}) { $candidates += (Join-Path ${env:ProgramFiles(x86)} "qemu\qemu-system-x86_64.exe") }
        foreach ($c in $candidates) { if ($c -and (Test-Path $c)) { return $c } }
        $cmd = Get-Command "qemu-system-x86_64.exe" -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
        return $null
    }
    function Test-QemuReady {
        $q = Find-Qemu
        if (-not $q) { return $false }
        $out = (& $q "-device" "virtio-gpu-pci,help" 2>&1 | Out-String)
        if ($out -notmatch "options:") { return $false }
        $img = Join-Path (Split-Path -Parent $q) "qemu-img.exe"
        if (-not (Test-Path $img)) { return $false }
        $share = Join-Path (Split-Path -Parent $q) "share"
        $ovmf = @("edk2-x86_64-code.fd", "edk2-i386-code.fd") | ForEach-Object { Join-Path $share $_ } | Where-Object { Test-Path $_ }
        return [bool]$ovmf
    }

    if ($NoQemu) {
        Warn "Skipped the QEMU check (-NoQemu). Run `pocketdroid doctor` later."
    } elseif (Test-QemuReady) {
        Say "QEMU and the UEFI firmware are ready."
    } else {
        Say ""
        Say "Pocketdroid needs QEMU with its desktop modules and the UEFI firmware."
        $winget = Get-Command "winget.exe" -ErrorAction SilentlyContinue
        if ($winget) {
            Say "Installing QEMU with winget (Windows may ask for administrator permission)..."
            & winget install --id SoftwareFreedomConservancy.QEMU -e --accept-package-agreements --accept-source-agreements
            if ($LASTEXITCODE -eq 0 -and (Test-QemuReady)) {
                Say "QEMU and the UEFI firmware are ready now."
            } else {
                Warn "QEMU is not ready yet. Run `pocketdroid doctor` to see what is missing, or install QEMU from https://www.qemu.org/download/#windows"
            }
        } else {
            Warn "winget was not found, so QEMU was not installed."
            Say "Install QEMU for Windows from https://www.qemu.org/download/#windows (with the desktop/GTK parts), then run: pocketdroid doctor"
        }
    }

    Say ""
    Say "Pocketdroid is installed in $InstallDir."
    $guiExe = Join-Path $InstallDir "pocketdroid_gui.exe"
    Say "Open it from the Start Menu shortcut (if selected), or run: `"$guiExe`""
    Say "Check this PC in a new terminal with: pocketdroid doctor"
    if (-not $NoLaunch -and -not [Console]::IsInputRedirected) {
        Start-Process -FilePath (Join-Path $InstallDir "pocketdroid_gui.exe") -WorkingDirectory $InstallDir
    }
} finally {
    if ($Temp -and (Test-Path $Temp)) { Remove-Item $Temp -Recurse -Force -ErrorAction SilentlyContinue }
}
