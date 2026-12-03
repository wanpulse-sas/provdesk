use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn is_silent_install(args: &[String]) -> bool {
    args.first().map(String::as_str) == Some("--silent-install")
}

pub fn run_installer(command: &mut Command) -> io::Result<i32> {
    command
        .status()?
        .code()
        .ok_or_else(|| io::Error::other("installer terminated without an exit code"))
}

pub fn log_failure(directory: &Path, product: &str, message: &str) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let path = directory.join(format!("{product}-installer.log"));
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let line = format!("utc_epoch={timestamp} pid={} {message}\n", process::id());
    OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())
}
