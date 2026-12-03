[CmdletBinding()]
param(
    [switch]$SkipSystemPackages
)

$ErrorActionPreference = "Stop"

function Write-Step {
    param([string]$Message)

    Write-Host ""
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Test-Command {
    param([string]$Name)

    return [bool](Get-Command $Name -ErrorAction SilentlyContinue)
}

function Add-SessionPath {
    param([string]$Path)

    if ((Test-Path $Path) -and ($env:Path -notlike "*$Path*")) {
        $env:Path = "$Path;$env:Path"
    }
}

function Refresh-SessionPaths {
    Add-SessionPath (Join-Path ([Environment]::GetFolderPath("ProgramFiles")) "nodejs")
    Add-SessionPath (Join-Path $env:USERPROFILE ".cargo\bin")
}

function Install-WingetPackage {
    param(
        [string]$Id,
        [string]$Name,
        [string]$Override
    )

    Write-Step "Installing $Name"
    $wingetArguments = @(
        "install",
        "--id", $Id,
        "--exact",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity"
    )

    if ($Override) {
        $wingetArguments += @("--override", $Override)
    }

    & winget @wingetArguments

    if ($LASTEXITCODE -ne 0) {
        throw "winget could not install $Name. See https://v2.tauri.app/start/prerequisites/."
    }

    Refresh-SessionPaths
}

function Test-MsvcBuildTools {
    $vswhere = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Microsoft Visual Studio\Installer\vswhere.exe"

    if (-not (Test-Path $vswhere)) {
        return $false
    }

    $installation = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null

    return -not [string]::IsNullOrWhiteSpace(($installation -join ""))
}

if ($env:OS -ne "Windows_NT") {
    throw "Wichframe setup targets Windows."
}

$repoRoot = Split-Path $PSScriptRoot -Parent
Set-Location $repoRoot
Refresh-SessionPaths

if (-not $SkipSystemPackages) {
    if (-not (Test-Command "winget")) {
        throw "winget is unavailable. Install App Installer from Microsoft Store, then rerun this script."
    }

    if (-not (Test-Command "node")) {
        Install-WingetPackage -Id "OpenJS.NodeJS.LTS" -Name "Node.js LTS"
    }

    if (-not (Test-Command "cargo")) {
        Install-WingetPackage -Id "Rustlang.Rustup" -Name "Rust"
    }

    if (-not (Test-MsvcBuildTools)) {
        Install-WingetPackage -Id "Microsoft.VisualStudio.2022.BuildTools" -Name "Visual Studio C++ Build Tools" -Override "--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    }

    Install-WingetPackage -Id "Microsoft.EdgeWebView2Runtime" -Name "Microsoft Edge WebView2 Runtime"
}

Refresh-SessionPaths

if (-not (Test-Command "npm")) {
    throw "npm is unavailable. Install Node.js 20.19 or newer and reopen PowerShell."
}

if (-not (Test-Command "cargo")) {
    throw "cargo is unavailable. Install Rust 1.77.2 or newer and reopen PowerShell."
}

Write-Step "Installing JavaScript dependencies"
& npm install

if ($LASTEXITCODE -ne 0) {
    throw "npm install failed."
}

Write-Step "Fetching Rust dependencies"
& cargo fetch --manifest-path (Join-Path $repoRoot "src-tauri\Cargo.toml")

if ($LASTEXITCODE -ne 0) {
    throw "cargo fetch failed."
}

$ffmpeg = Join-Path $repoRoot "src-tauri\binaries\ffmpeg-x86_64-pc-windows-msvc.exe"
$ffprobe = Join-Path $repoRoot "src-tauri\binaries\ffprobe-x86_64-pc-windows-msvc.exe"

if (-not (Test-Path $ffmpeg) -or -not (Test-Path $ffprobe)) {
    Write-Warning "FFmpeg sidecars are missing. Add ffmpeg.exe and ffprobe.exe to src-tauri\binaries before packaging."
}

Write-Step "Dependencies installed"
Write-Host "Run: npm run tauri:dev"
