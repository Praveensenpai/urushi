param([Parameter(Mandatory)][string]$Binary)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$ProgressPreference = 'SilentlyContinue'

$repoRoot = (Get-Location).Path
$version = (Select-String -Path (Join-Path $repoRoot 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $version) { throw 'Could not read version from Cargo.toml' }

$work = Join-Path $env:RUNNER_TEMP 'Urushi packaging'
$stage = Join-Path $work 'package'
$dist = Join-Path $repoRoot 'dist'
$archive = Join-Path $dist 'urushi-windows-x86_64.zip'
$installer = Join-Path $dist 'urushi-windows-x86_64-setup.exe'
$source = Join-Path $dist 'ffmpeg-9.1-source.tar.gz'
New-Item -ItemType Directory -Path $stage, $dist -Force | Out-Null

function Get-VerifiedFile($Url, $Destination, $Expected) {
    curl.exe -fsSL --retry 3 --output $Destination $Url
    if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $Expected) {
        throw "Unexpected checksum for $Url"
    }
}

$ffmpeg = Join-Path $work 'ffmpeg.7z'
Get-VerifiedFile 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-full_build.7z' $ffmpeg '1a86f2c8b51b4990ae9a0b0f8bd4f345f5c79389d293ac3fda128a58ec507b16'
Get-VerifiedFile 'https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/74e4393595cf2b5857f0da925c4e0dd74ea306e5' $source '4ae3618b0d38a14bb8f86a6b90de63c4b6b55d4de8e812a4900d07d2188b54de'
7z x -y "-o$work" $ffmpeg | Out-Null
$tools = Join-Path $work 'ffmpeg-9.1-full_build'

$mpvArchive = Join-Path $work 'mpv.7z'
$mpvDir = Join-Path $work 'mpv-extract'
$mpvLicense = Join-Path $stage 'mpv-LICENSE.txt'
Get-VerifiedFile 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-x86_64-20261210-git-afd386480c.7z' $mpvArchive 'f91b579ecbbf620c7dcd4de100e5a79589fb5ea224e9d2e95c78c792d5eea63a'
Get-VerifiedFile 'https://raw.githubusercontent.com/mpv-player/mpv/afd386480c/LICENSE.GPL' $mpvLicense 'edaef632cbb643e4e7a221717a6c441a4c1a7c918e6e4d56debc3d8739b233f6'
New-Item -ItemType Directory -Path $mpvDir -Force | Out-Null
7z x -y "-o$mpvDir" $mpvArchive | Out-Null

Copy-Item $Binary "$stage\Urushi.exe"
Copy-Item "$tools\bin\ffmpeg.exe", "$tools\bin\ffprobe.exe" $stage
Copy-Item "$mpvDir\mpv.exe", "$mpvDir\mpv.com", "$mpvDir\d3dcompiler_43.dll" $stage
if (Test-Path -LiteralPath "$mpvDir\mpv") {
    Copy-Item "$mpvDir\mpv" "$stage\mpv" -Recurse -Force
}
Copy-Item "$tools\LICENSE" "$stage\FFmpeg-LICENSE.txt"
Copy-Item "$tools\README.txt" "$stage\FFmpeg-build.txt"
Copy-Item LICENSE "$stage\Urushi-LICENSE.txt"
Copy-Item shaders/LICENSE-Anime4K.txt $stage
Copy-Item WINDOWS.md "$stage\README.txt"

7z a -tzip -mx=5 $archive "$stage\*" | Out-Null

$isccCmd = Get-Command iscc -ErrorAction SilentlyContinue
$iscc = if ($isccCmd) { $isccCmd.Source } else { "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path -LiteralPath $iscc)) {
    throw "Inno Setup compiler (iscc.exe) not found at $iscc"
}
$iss = Join-Path $repoRoot '.github\installer\urushi.iss'
$icon = Join-Path $repoRoot 'assets\urushi.ico'
& $iscc "/DAppVersion=$version" "/DStageDir=$stage" "/DOutputDir=$dist" "/DIconFile=$icon" $iss
if (-not (Test-Path -LiteralPath $installer)) {
    throw "Installer was not generated at $installer"
}

foreach ($file in @($installer, $archive, $source)) {
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $file)" | Set-Content -LiteralPath "$file.sha256" -Encoding ascii
}

& "$PSScriptRoot\windows-smoke.ps1" -Installer $installer -Work $work
