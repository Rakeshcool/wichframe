[CmdletBinding()]
param(
    [string]$Destination
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

if (-not $Destination) {
    $Destination = Join-Path (Split-Path $PSScriptRoot -Parent) "src-tauri\binaries"
}

$archiveUrl = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-n8.1-latest-win64-lgpl-8.1.zip"
$archiveSha256 = "eee5269940101b6f5b8474edc04422d91c0d82511aa74b8980941ae91e029c51"
$ffmpegSha256 = "8965cba9e2bd199234a76853726b962ed74c2d4ff841d7fdceb67ac48b071d0a"
$ffprobeSha256 = "c0a7af1089cf8efd248973b5c15a5a3521d72e13fe5fa3cb7aa4ffb137cee10c"

$ffmpegTarget = Join-Path $Destination "ffmpeg-x86_64-pc-windows-msvc.exe"
$ffprobeTarget = Join-Path $Destination "ffprobe-x86_64-pc-windows-msvc.exe"

function Get-Sha256 {
    param([string]$Path)

    return (Get-FileHash -Path $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

if ((Test-Path $ffmpegTarget) -and (Test-Path $ffprobeTarget)) {
    $existingFfmpeg = Get-Sha256 $ffmpegTarget
    $existingFfprobe = Get-Sha256 $ffprobeTarget

    if (($existingFfmpeg -eq $ffmpegSha256) -and ($existingFfprobe -eq $ffprobeSha256)) {
        Write-Host "FFmpeg sidecars already present and verified."
        return
    }
}

$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ("wichframe-ffmpeg-" + [Guid]::NewGuid().ToString("N"))
$archive = Join-Path $tempRoot "ffmpeg.zip"
$extract = Join-Path $tempRoot "extract"

New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null

try {
    Write-Host "Downloading pinned FFmpeg n8.1.4 build..."
    Invoke-WebRequest -Uri $archiveUrl -OutFile $archive -UseBasicParsing

    $actualArchiveSha = Get-Sha256 $archive

    if ($actualArchiveSha -ne $archiveSha256) {
        throw "FFmpeg archive checksum mismatch. Expected $archiveSha256 but got $actualArchiveSha."
    }

    Expand-Archive -Path $archive -DestinationPath $extract -Force

    $ffmpeg = Get-ChildItem -Path $extract -Filter "ffmpeg.exe" -File -Recurse | Select-Object -First 1
    $ffprobe = Get-ChildItem -Path $extract -Filter "ffprobe.exe" -File -Recurse | Select-Object -First 1

    if (-not $ffmpeg -or -not $ffprobe) {
        throw "The FFmpeg archive did not contain ffmpeg.exe and ffprobe.exe."
    }

    $actualFfmpegSha = Get-Sha256 $ffmpeg.FullName
    $actualFfprobeSha = Get-Sha256 $ffprobe.FullName

    if ($actualFfmpegSha -ne $ffmpegSha256) {
        throw "ffmpeg.exe checksum mismatch. Expected $ffmpegSha256 but got $actualFfmpegSha."
    }

    if ($actualFfprobeSha -ne $ffprobeSha256) {
        throw "ffprobe.exe checksum mismatch. Expected $ffprobeSha256 but got $actualFfprobeSha."
    }

    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    Copy-Item -Path $ffmpeg.FullName -Destination $ffmpegTarget -Force
    Copy-Item -Path $ffprobe.FullName -Destination $ffprobeTarget -Force

    if ((Get-Sha256 $ffmpegTarget) -ne $ffmpegSha256) {
        throw "The installed ffmpeg.exe failed verification."
    }

    if ((Get-Sha256 $ffprobeTarget) -ne $ffprobeSha256) {
        throw "The installed ffprobe.exe failed verification."
    }

    Write-Host "FFmpeg sidecars downloaded, verified, and installed in $Destination."
} finally {
    if (Test-Path $tempRoot) {
        Remove-Item -Path $tempRoot -Recurse -Force
    }
}
