use std::ffi::OsStr;
use std::process::Command;

/// Spawn a helper process without a console window on Windows.
pub fn sys_cmd(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let mut cmd = cmd;
        cmd.creation_flags(CREATE_NO_WINDOW);
        return cmd;
    }
    #[cfg(not(windows))]
    cmd
}
