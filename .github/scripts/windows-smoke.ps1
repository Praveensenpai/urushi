param([Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Work)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Get-VerifiedFile($Url, $Destination, $Expected) {
    curl.exe -fsSL --retry 3 --output $Destination $Url
    if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $Expected) {
        throw "Unexpected checksum for $Url"
    }
}

# The runner has no physical GPU. These files stay outside the published installer and ZIP.
$mesa = Join-Path $Work 'mesa.7z'
$loader = Join-Path $Work 'loader.tar.zst'
Get-VerifiedFile 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.3/mesa3d-26.3.3-release-msvc.7z' $mesa '13e1eac06eae95235d9fc539479e76249aae620073db2a9f3724c25a4d92f48c'
Get-VerifiedFile 'https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-vulkan-loader-1~1.4.370.0-1-any.pkg.tar.zst' $loader 'af736b3a5b1fa4d97fc6543ef3e294635c13fbb359939b969c467f8dff942e05'
7z x -y "-o$Work" $mesa x64/lvp_icd.x86_64.json x64/vulkan_lvp.dll | Out-Null
7z x -y "-o$Work" $loader | Out-Null
7z x -y "-o$Work" "$Work\loader.tar" mingw64/bin/vulkan-1.dll | Out-Null

$installDir = Join-Path $Work "User's Apps\Urushi"
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7E2D94D1-4B7C-4A9E-9B51-3E8A6C0F4D21}_is1'
$markerKey = 'HKCU:\Software\Urushi'
$startMenuShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Urushi.lnk'

function Get-RawUserPath {
    $envKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    if (-not $envKey) { return '' }
    try {
        $val = $envKey.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        return [string]$val
    } finally {
        $envKey.Close()
    }
}

function Test-PathHasDir([string]$PathValue, [string]$Dir) {
    $target = $Dir.TrimEnd('\').ToLowerInvariant()
    foreach ($entry in ($PathValue -split ';')) {
        if ($entry.Trim().Trim('"').TrimEnd('\').ToLowerInvariant() -eq $target) {
            return $true
        }
    }
    return $false
}

function Test-InstalledApp {
    $setupProc = Start-Process -FilePath $Installer `
        -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR=`"$installDir`"" `
        -Wait -PassThru
    if ($setupProc.ExitCode -ne 0) { throw "Installer exited with $($setupProc.ExitCode)" }

    foreach ($name in @('Urushi.exe', 'ffmpeg.exe', 'ffprobe.exe', 'mpv.exe', 'mpv.com', 'd3dcompiler_43.dll', 'mpv\fonts.conf', 'unins000.exe', 'FFmpeg-LICENSE.txt', 'mpv-LICENSE.txt', 'Urushi-LICENSE.txt')) {
        $file = Join-Path $installDir $name
        if (-not (Test-Path -LiteralPath $file)) {
            throw "Expected installed file missing: $file"
        }
    }
    if (-not (Test-Path -LiteralPath $uninstallKey)) {
        throw "Uninstall registry entry missing: $uninstallKey"
    }
    if (-not (Test-Path -LiteralPath $startMenuShortcut)) {
        throw "Start Menu shortcut missing: $startMenuShortcut"
    }
    $userPathAfterInstall = Get-RawUserPath
    if (-not (Test-PathHasDir $userPathAfterInstall $installDir)) {
        throw "User PATH did not contain $installDir after install (PATH=$userPathAfterInstall)"
    }
    Write-Host "Installed to $installDir and added to user PATH"

    # Verify ffmpeg and ffprobe resolve through the installed PATH entry.
    $env:VK_LOADER_DEBUG = 'error,warn'
    $env:PATH = "$installDir;$Work\mingw64\bin;$env:SystemRoot\System32;$env:SystemRoot"
    $env:SLINT_BACKEND = 'winit-software'
    Copy-Item "$Work\mingw64\bin\vulkan-1.dll" $installDir

    $ffmpegFound = (Get-Command ffmpeg -ErrorAction Stop).Source
    $ffprobeFound = (Get-Command ffprobe -ErrorAction Stop).Source
    $mpvFound = (Get-Command mpv -ErrorAction Stop).Source
    if ($ffmpegFound -ne (Join-Path $installDir 'ffmpeg.exe') -or $ffprobeFound -ne (Join-Path $installDir 'ffprobe.exe') -or (Split-Path -Parent $mpvFound) -ne $installDir) {
        throw "Unexpected tool resolution: $ffmpegFound, $ffprobeFound, $mpvFound"
    }

    $exe = Join-Path $installDir 'Urushi.exe'
    $testVideo = Join-Path $Work 'Episode [01].mkv'
    $report = Join-Path $Work 'report.json'

    & ffmpeg -v error -f lavfi -i testsrc2=size=160x90:rate=5:duration=2 -c:v ffv1 $testVideo
    $probe = Start-Process -FilePath $exe -ArgumentList '--probe-json' -WorkingDirectory $Work -RedirectStandardOutput $report -Wait -PassThru
    if ($probe.ExitCode -ne 0) { throw "Preflight exited with $($probe.ExitCode)" }
    $checks = Get-Content -Raw $report | ConvertFrom-Json
    $checks.checks | Format-Table name, status, detail
    if (!$checks.ffmpeg_version -or !$checks.ffprobe_version -or !$checks.mpv_version -or !$checks.libplacebo_available -or !$checks.gpu_test_ok -or
        !($checks.encoders | Where-Object { $_.name -eq 'libx265' -and $_.test_encode_ok }) -or
        @($checks.shaders | Where-Object { $_.exists }).Count -ne 10) {
        Get-Content $report
        throw 'Bundled tool or software Vulkan check failed'
    }

    $config = Join-Path $env:APPDATA 'urushi'
    New-Item -ItemType Directory -Force $config | Out-Null
    '{"preset":"Mode1A","crf":"Crf14","resolution":"Source","output_template":"{name}.urushi.mkv","output_dir":null,"skip_if_done":true,"shader_dir_override":null}' |
        Out-File "$config\config.json" -Encoding utf8NoBOM -NoClobber
    $log = Join-Path $Work 'launch.log'
    $app = Start-Process -FilePath $exe -WorkingDirectory $Work -ArgumentList ('--file "' + $testVideo + '" --zoom 200 --verify-sample 1') -PassThru -RedirectStandardError $log
    try {
        $sample = "$env:LOCALAPPDATA\urushi\samples\sample_$($app.Id).mkv"
        for ($i = 0; $i -lt 120 -and !$app.HasExited; $i++) {
            $app.Refresh()
            if ($app.MainWindowHandle -ne 0 -and $app.Responding -and (Test-Path $sample)) { break }
            Start-Sleep -Seconds 1
        }
        if ($app.HasExited -or !$app.Responding -or !$app.MainWindowHandle -or !(Test-Path $sample)) {
            Get-Content $log
            throw "Window or sample unavailable at $sample"
        }
        Write-Host "Responsive window: $($app.MainWindowTitle)"
        $result = & ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,pix_fmt,width,height -of json $sample | Out-String | ConvertFrom-Json
        $video = $result.streams[0]
        $video | Format-List
        if ($video.codec_name -ne 'hevc' -or $video.pix_fmt -ne 'yuv420p10le' -or $video.width -ne 160 -or $video.height -ne 90) {
            throw 'The sample did not match the requested 10-bit HEVC settings'
        }
    } finally {
        if (!$app.HasExited) {
            if (!$app.CloseMainWindow() -or !$app.WaitForExit(5000)) { $app.Kill() }
        }
    }

    # Remove the CI-only vulkan-1.dll before verifying uninstall cleanup.
    Remove-Item -LiteralPath (Join-Path $installDir 'vulkan-1.dll') -Force -ErrorAction SilentlyContinue
    $uninst = Join-Path $installDir 'unins000.exe'
    $uninstProc = Start-Process -FilePath $uninst -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
    if ($uninstProc.ExitCode -ne 0) { throw "Uninstaller exited with $($uninstProc.ExitCode)" }
    for ($i = 0; $i -lt 30; $i++) {
        if (-not (Test-Path -LiteralPath $exe) -and -not (Test-PathHasDir (Get-RawUserPath) $installDir)) { break }
        Start-Sleep -Seconds 1
    }
    if (Test-Path -LiteralPath $exe) { throw "Urushi.exe still present after uninstall" }
    if (Test-Path -LiteralPath $uninstallKey) { throw "Uninstall registry entry still present after uninstall" }
    if (Test-Path -LiteralPath $markerKey) { throw "Urushi marker registry key still present after uninstall" }
    if (Test-Path -LiteralPath $startMenuShortcut) { throw "Start Menu shortcut still present after uninstall" }
    if (Test-PathHasDir (Get-RawUserPath) $installDir) {
        throw "User PATH still contained $installDir after uninstall"
    }
    Write-Host 'Silent uninstall cleaned up binaries, shortcut, registry keys, and user PATH'
}

# Elevated Windows runners ignore VK_DRIVER_FILES during driver discovery.
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Requires a disposable GitHub runner' }
$env:VK_DRIVER_FILES = "$Work\x64\lvp_icd.x86_64.json"
$drivers = 'HKLM:\SOFTWARE\Khronos\Vulkan\Drivers'
if (!(Test-Path $drivers)) { New-Item -Path $drivers -Force | Out-Null }
New-ItemProperty -Path $drivers -Name $env:VK_DRIVER_FILES -PropertyType DWord -Value 0 | Out-Null
try {
    Test-InstalledApp
} finally {
    Remove-ItemProperty -Path $drivers -Name $env:VK_DRIVER_FILES
}
