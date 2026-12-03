use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(crate) fn cleanup_filter(installer_pid: u32, parent_pid: Option<u32>) -> String {
    let mut filter = format!(r#" /FI "PID ne {installer_pid}""#);
    if let Some(pid) = parent_pid {
        filter.push_str(&format!(r#" /FI "PID ne {pid}""#));
    }
    filter
}

pub(crate) fn verify_installed_payload(
    source: &Path,
    installed: &Path,
    registered_location: &Path,
    expected_version: &str,
    registered_version: &str,
    flutter: bool,
) -> io::Result<()> {
    if registered_location.as_os_str().is_empty() || installed.parent() != Some(registered_location)
    {
        return Err(io::Error::other(format!(
            "Unexpected InstallLocation '{}' for '{}'",
            registered_location.display(),
            installed.display()
        )));
    }
    if expected_version != registered_version {
        return Err(io::Error::other(format!(
            "Expected DisplayVersion '{expected_version}', found '{registered_version}'"
        )));
    }
    verify_file(source, installed, expected_version)?;
    if flutter {
        // The Windows runner loads the Rust implementation from this sibling DLL.
        let core = "librustdesk.dll";
        verify_file(
            &source.with_file_name(core),
            &installed.with_file_name(core),
            expected_version,
        )?;
    }
    Ok(())
}

fn verify_file(source: &Path, installed: &Path, version: &str) -> io::Result<()> {
    let identical = matches_payload(source, installed).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Cannot verify installed file '{}': {error}",
                installed.display()
            ),
        )
    })?;
    if !identical {
        return Err(io::Error::other(format!(
            "Installed file '{}' differs from the {version} payload",
            installed.display()
        )));
    }
    Ok(())
}

fn matches_payload(source: &Path, installed: &Path) -> io::Result<bool> {
    let mut source = File::open(source)?;
    let mut installed = File::open(installed)?;
    let mut remaining = source.metadata()?.len();
    if remaining == 0 || installed.metadata()?.len() != remaining {
        return Ok(false);
    }
    let mut expected = [0; 8192];
    let mut actual = [0; 8192];
    while remaining > 0 {
        let n = remaining.min(expected.len() as u64) as usize;
        source.read_exact(&mut expected[..n])?;
        installed.read_exact(&mut actual[..n])?;
        if expected[..n] != actual[..n] {
            return Ok(false);
        }
        remaining -= n as u64;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, process};

    #[test]
    fn silent_install_rejects_stale_or_missing_executable_even_with_current_registry_version() {
        let dir = env::temp_dir().join(format!("provdesk-installed-payload-{}", process::id()));
        fs::create_dir(&dir).unwrap();
        let payload = dir.join("source");
        fs::create_dir(&payload).unwrap();
        let source = payload.join("source.exe");
        let installed = dir.join("ProVdesk.exe");
        let core = payload.join("librustdesk.dll");
        let installed_core = dir.join("librustdesk.dll");
        fs::write(&source, b"current").unwrap();
        fs::write(&core, b"release").unwrap();
        fs::copy(&core, &installed_core).unwrap();
        let verify = |location: &Path, version| {
            verify_installed_payload(&source, &installed, location, "1.5.0.42", version, true)
        };
        assert!(verify(&dir, "1.5.0.42").is_err());
        fs::write(&installed, b"earlier").unwrap();
        assert!(verify(&dir, "1.5.0.42").is_err());
        fs::copy(&source, &installed).unwrap();
        assert!(verify(&dir, "1.5.0.41").is_err());
        assert!(verify(&dir.join("old"), "1.5.0.42").is_err());
        fs::remove_file(&installed_core).unwrap();
        assert!(verify(&dir, "1.5.0.42").is_err());
        verify_installed_payload(&source, &installed, &dir, "1.5.0.42", "1.5.0.42", false)
            .unwrap();
        fs::write(&installed_core, b"outdate").unwrap();
        assert!(verify(&dir, "1.5.0.42").is_err());
        fs::copy(core, installed_core).unwrap();
        verify(&dir, "1.5.0.42").unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn silent_install_cleanup_keeps_both_the_installer_and_its_waiting_launcher() {
        assert_eq!(
            cleanup_filter(17, Some(12)),
            r#" /FI "PID ne 17" /FI "PID ne 12""#
        );
        assert_eq!(cleanup_filter(17, None), r#" /FI "PID ne 17""#);
    }
}
