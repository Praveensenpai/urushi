use std::process::Command;

/// Prefer tools shipped beside the Windows executable, independent of the working directory.
pub fn command(tool: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let bundled = std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name(format!("{tool}.exe")))
            .filter(|path| path.is_file());
        let mut cmd = bundled.map_or_else(|| Command::new(tool), Command::new);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(tool)
}

pub fn async_command(tool: &str) -> tokio::process::Command {
    command(tool).into()
}

pub fn async_command_path(path: &std::path::Path) -> tokio::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(path);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.into()
    }
    #[cfg(not(windows))]
    tokio::process::Command::new(path)
}

/// Import the device selected by an explicit Vulkan driver override, including
/// software devices that libplacebo skips during automatic GPU selection.
pub fn shader_command() -> tokio::process::Command {
    let mut cmd = async_command("ffmpeg");
    if std::env::var_os("VK_DRIVER_FILES").is_some() {
        cmd.args([
            "-init_hw_device",
            "vulkan=urushi",
            "-filter_hw_device",
            "urushi",
        ]);
    }
    cmd
}
