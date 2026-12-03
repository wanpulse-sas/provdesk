use crate::{
    app_dir_name,
    bin_reader::{normalize_path, BinaryReader},
    child_command, setup,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

const BRAND: &str = "ProVdesk";
const CORE_DLL: &str = "librustdesk.dll";

pub(super) fn handles(args: &[String]) -> bool {
    cfg!(windows) && option_env!("RUSTDESK_APP_NAME") == Some(BRAND)
        && args.first().map(String::as_str) == Some("--silent-install")
}

pub(super) fn run(args: Vec<String>) -> ! {
    let reader = BinaryReader::new();
    let product = reader
        .as_ref()
        .map(|r| app_dir_name(&r.exe))
        .unwrap_or_else(|_| BRAND.to_owned());
    let (code, message) = match reader.and_then(|reader| install(reader, args)) {
        Ok(0) => process::exit(0),
        Ok(code) => (code, format!("Installer exited with code {code}")),
        Err(message) => (1, message),
    };
    let directory = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    if let Err(error) = log_failure(&directory, &product, &message) {
        eprintln!("{message}; could not write installer log: {error}");
    }
    process::exit(code);
}

fn install(reader: BinaryReader, args: Vec<String>) -> Result<i32, String> {
    let expected_exe = package_digest(&reader, &reader.exe)?;
    let dll = PathBuf::from(&reader.exe).with_file_name(CORE_DLL);
    let expected_dll = package_digest(&reader, &dll.to_string_lossy())?;
    let path = setup(reader, None, true, &args, &mut false)
        .ok_or_else(|| "Could not locate the extraction directory".to_owned())?;
    // The Windows runner loads the installation code from this DLL.
    verify_extracted(&path, expected_exe)?;
    verify_extracted(&path.with_file_name(CORE_DLL), expected_dll)?;
    run_installer(&mut child_command(path, args, false))
        .map_err(|error| format!("Could not run the silent installer: {error}"))
}

fn package_digest(reader: &BinaryReader, path: &str) -> Result<&'static [u8], String> {
    let key = normalize_path(path);
    reader.files.iter()
        .find(|f| normalize_path(&f.path) == key)
        .map(|f| f.md5_code)
        .ok_or_else(|| format!("Installer package has no entry for {path}"))
}

fn verify_extracted(path: &Path, expected: &[u8]) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let read_error = |error| format!("Cannot read extracted {name}: {error}");
    let mut file = File::open(path).map_err(read_error)?;
    let mut digest = md5::Context::new();
    let size = io::copy(&mut file, &mut digest).map_err(read_error)?;
    if size == 0 || format!("{:x}", digest.compute()).as_bytes() != expected {
        return Err(format!(
            "Extracted {name} is empty or differs from the installer package"
        ));
    }
    Ok(())
}

fn run_installer(command: &mut Command) -> io::Result<i32> {
    command
        .status()?
        .code()
        .ok_or_else(|| io::Error::other("installer terminated without an exit code"))
}

fn log_failure(directory: &Path, product: &str, message: &str) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let path = directory.join(format!("{product}-installer.log"));
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let line = format!("utc_epoch={timestamp} pid={} {message}\n", process::id());
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

#[cfg(test)]
mod tests;
