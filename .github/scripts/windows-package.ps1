param([Parameter(Mandatory)][string]$Binary)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$ProgressPreference = 'SilentlyContinue'
$work = Join-Path $env:RUNNER_TEMP 'Urushi packaging'
$stage = Join-Path $work 'package'
$dist = Join-Path $PWD 'dist'
$archive = Join-Path $dist 'urushi-windows-x86_64.zip'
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
Copy-Item $Binary "$stage\Urushi.exe"
Copy-Item "$tools\bin\ffmpeg.exe", "$tools\bin\ffprobe.exe" $stage
Copy-Item "$tools\LICENSE" "$stage\FFmpeg-LICENSE.txt"
Copy-Item "$tools\README.txt" "$stage\FFmpeg-build.txt"
Copy-Item LICENSE "$stage\Urushi-LICENSE.txt"
Copy-Item shaders/LICENSE-Anime4K.txt $stage
Copy-Item WINDOWS.md "$stage\README.txt"
7z a -tzip -mx=5 $archive "$stage\*" | Out-Null
foreach ($file in @($archive, $source)) {
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $file)" | Set-Content -LiteralPath "$file.sha256" -Encoding ascii
}

$extracted = Join-Path $work "User's Videos"
7z x -y "-o$extracted" $archive | Out-Null
& "$PSScriptRoot\windows-smoke.ps1" -Directory $extracted -Work $work
