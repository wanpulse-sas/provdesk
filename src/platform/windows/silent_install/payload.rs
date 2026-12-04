use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(crate) fn cleanup_filter(pid: u32, parent: Option<u32>) -> String {
    let mut filter = format!(r#" /FI "PID ne {pid}""#);
    if let Some(parent) = parent {
        filter.push_str(&format!(r#" /FI "PID ne {parent}""#));
    }
    filter
}

pub(crate) fn matches_service_command(command: &Path, installed: &Path) -> bool {
    let Some(command) = command.to_str() else { return false };
    let parts = if let Some(quoted) = command.strip_prefix('"') {
        quoted.split_once('"').filter(|(_, args)| args.starts_with([' ', '\t']))
    } else {
        command.split_once([' ', '\t'])
    };
    parts.is_some_and(|(program, args)| {
        let mode = args.trim_start_matches([' ', '\t']).split([' ', '\t']).next();
        installed.as_os_str().eq_ignore_ascii_case(OsStr::new(program))
            && matches!(mode, Some("--service" | "\"--service\""))
    })
}

pub(crate) fn verify(
    source: &Path,
    installed: &Path,
    location: &Path,
    version: &str,
    registered: &str,
    flutter: bool,
) -> io::Result<()> {
    if location.as_os_str().is_empty() || installed.parent() != Some(location) {
        return Err(io::Error::other(format!("Unexpected InstallLocation '{}'", location.display())));
    }
    if version != registered {
        return Err(io::Error::other(format!("Expected DisplayVersion '{version}', found '{registered}'")));
    }
    verify_file(source, installed, version)?;
    if flutter {
        let core = "librustdesk.dll";
        verify_file(&source.with_file_name(core), &installed.with_file_name(core), version)?;
    }
    Ok(())
}

fn verify_file(source: &Path, target: &Path, version: &str) -> io::Result<()> {
    let open = |path: &Path| {
        File::open(path).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
    };
    let mut source = open(source)?;
    let mut installed = open(target)?;
    let mut remaining = source.metadata()?.len();
    let mismatch = || {
        io::Error::other(format!("Installed {} differs from the {version} payload", target.display()))
    };
    if remaining == 0 || installed.metadata()?.len() != remaining {
        return Err(mismatch());
    }
    let mut expected = [0; 8192];
    let mut actual = [0; 8192];
    while remaining > 0 {
        let count = remaining.min(expected.len() as u64) as usize;
        source.read_exact(&mut expected[..count])?;
        installed.read_exact(&mut actual[..count])?;
        if expected[..count] != actual[..count] {
            return Err(mismatch());
        }
        remaining -= count as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, process};

    #[test]
    fn only_the_installed_executable_in_service_mode_confirms_registration() {
        let installed = Path::new(r"C:\Program Files\ProVdesk\ProVdesk.exe");
        let matches = |line: &str| matches_service_command(Path::new(line), installed);
        assert!(matches(r#""C:\Program Files\ProVdesk\ProVdesk.exe" --service"#));
        assert!(matches(r#""c:\Program Files\proVdesk\provdesk.EXE"  "--service""#));
        assert!(matches_service_command(
            Path::new(r"C:\Apps\ProVdesk.exe --service"),
            Path::new(r"C:\Apps\ProVdesk.exe")
        ));
        assert!(!matches(r#""C:\Program Files\ProVdesk\ProVdesk.exe" --import-config "C:\Temp\settings.toml""#));
        assert!(!matches(r#""C:\Temp\ProVdesk.exe" --service"#));
        assert!(!matches(r#""C:\Program Files\ProVdesk\ProVdesk.exe" --service-helper"#));
        assert!(!matches(r"C:\Program Files\ProVdesk\ProVdesk.exe --service"));
    }

    #[test]
    fn cleanup_preserves_the_installer_and_only_its_waiting_parent() {
        assert_eq!(cleanup_filter(17, None), r#" /FI "PID ne 17""#);
        assert_eq!(cleanup_filter(17, Some(12)), r#" /FI "PID ne 17" /FI "PID ne 12""#);
    }

    #[test]
    fn verifies_registry_and_installed_files_against_the_current_payload() {
        let dir = env::temp_dir().join(format!("provdesk-installed-payload-{}", process::id()));
        fs::create_dir(&dir).unwrap();
        let payload = dir.join("source");
        fs::create_dir(&payload).unwrap();
        let source = payload.join("source.exe");
        let installed = dir.join("ProVdesk.exe");
        let source_core = payload.join("librustdesk.dll");
        let installed_core = dir.join("librustdesk.dll");
        let check = |location: &Path, version| verify(&source, &installed, location, "1.5.0.42", version, true);
        fs::write(&source, b"current").unwrap();
        fs::write(&source_core, b"correct").unwrap();
        fs::copy(&source_core, &installed_core).unwrap();
        assert!(check(&dir, "1.5.0.42").is_err());
        fs::write(&installed, b"earlier").unwrap();
        assert!(check(&dir, "1.5.0.42").is_err());
        fs::copy(&source, &installed).unwrap();
        assert!(check(&dir, "1.5.0.41").is_err());
        assert!(check(&dir.join("old"), "1.5.0.42").is_err());
        fs::remove_file(&installed_core).unwrap();
        assert!(check(&dir, "1.5.0.42").is_err());
        verify(&source, &installed, &dir, "1.5.0.42", "1.5.0.42", false).unwrap();
        fs::write(&installed_core, b"earlier").unwrap();
        assert!(check(&dir, "1.5.0.42").is_err());
        fs::copy(source_core, installed_core).unwrap();
        check(&dir, "1.5.0.42").unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
