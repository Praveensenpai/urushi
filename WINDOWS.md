Urushi for Windows x64

Recommended: run urushi-windows-x86_64-setup.exe to install Urushi for the
current user (no administrator privileges required) or for all users. The
installer adds a Start Menu shortcut, an optional Desktop shortcut, an
Installed apps uninstaller entry, and optionally adds the install folder to
PATH so urushi, ffmpeg, ffprobe, and mpv are available from any terminal.

Portable option: extract the entire urushi-windows-x86_64.zip to a writable
folder and keep Urushi.exe, ffmpeg.exe, ffprobe.exe, mpv.exe, mpv.com,
d3dcompiler_43.dll, and the mpv folder together.

Both packages are unsigned. Verify the release SHA-256 checksum before running.
Both include the Anime4K HQ shaders, FFmpeg tools, and mpv. A Vulkan-capable
GPU with current drivers is required.

Urushi stores settings and the queue in %APPDATA%\urushi. Extracted shaders,
preview caches and verification samples use %LOCALAPPDATA%\urushi.

Urushi is MIT licensed. See Urushi-LICENSE.txt and LICENSE-Anime4K.txt.
FFmpeg and ffprobe run as separate programs. This release contains the original
64-bit GPLv3 executables from Gyan's FFmpeg 9.1 full build.
See FFmpeg-LICENSE.txt for the license and FFmpeg-build.txt for build details.
The matching ffmpeg-9.1-source.tar.gz is available on the same Urushi release
page at https://github.com/Praveensenpai/urushi/releases.
Upstream binaries and build information are available at
https://github.com/GyanD/codexffmpeg/releases/tag/9.1
The upstream FFmpeg source revision is
https://github.com/FFmpeg/FFmpeg/tree/74e4393595cf2b5857f0da925c4e0dd74ea306e5

mpv runs as a separate program. This release contains the 64-bit build
mpv-x86_64-20261210-git-afd386480c from shinchiro/mpv-winbuild-cmake
(https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210).
See mpv-LICENSE.txt for the GPLv2+ license.
The upstream mpv source revision is
https://github.com/mpv-player/mpv/tree/afd386480c27e8556e9fdef503a9ca82ab754d4f
