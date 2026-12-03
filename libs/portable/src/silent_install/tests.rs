use super::{handles, log_failure, run_installer, verify_extracted, BRAND};
use std::{
    io::ErrorKind,
    process::Command,
    time::{Duration, Instant},
};

#[test]
fn only_the_silent_install_command_waits() {
    let args = |values: &[&str]| values.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let branded = cfg!(windows) && option_env!("RUSTDESK_APP_NAME") == Some(BRAND);
    assert_eq!(branded, handles(&args(&[
        "--silent-install",
        "--install-service"
    ])));
    assert_eq!(branded, handles(&args(&["--silent-install"])));
    assert!(!handles(&[]));
    assert!(!handles(&args(&["--install"])));
    assert!(!handles(&args(&["--quick_support"])));
    assert!(!handles(&args(&["--connect", "--silent-install"])));
}

#[test]
fn installer_requires_the_expected_extracted_bytes() {
    let dir = std::env::temp_dir().join(format!("provdesk-verify-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let expected = format!("{:x}", md5::compute(b"new"));
    for name in ["ProVdesk.exe", "librustdesk.dll"] {
        let file = dir.join(name);
        assert!(verify_extracted(&file, expected.as_bytes()).is_err());
        for invalid in [b"".as_slice(), b"ne", b"old"] {
            std::fs::write(&file, invalid).unwrap();
            assert!(verify_extracted(&file, expected.as_bytes())
                .unwrap_err()
                .contains(name));
        }
        std::fs::write(&file, b"new").unwrap();
        verify_extracted(&file, expected.as_bytes()).unwrap();
        std::fs::remove_file(file).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn waits_for_installation_and_returns_the_child_exit_code() {
    for code in [0, 37] {
        #[cfg(windows)]
        let mut command = {
            let mut command = Command::new("powershell.exe");
            command
                .args(["-NoProfile", "-NonInteractive", "-Command"])
                .arg(format!("Start-Sleep -Milliseconds 200; exit {code}"));
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = Command::new("sh");
            command.arg("-c").arg(format!("sleep 0.2; exit {code}"));
            command
        };
        let start = Instant::now();
        assert_eq!(run_installer(&mut command).unwrap(), code);
        assert!(start.elapsed() >= Duration::from_millis(200));
    }
}

#[test]
fn a_missing_installer_is_an_error() {
    let dir = std::env::temp_dir().join(format!("provdesk-no-installer-{}", std::process::id()));
    let error = run_installer(&mut Command::new(dir.join("missing.exe"))).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn installer_errors_survive_a_subsequent_attempt() {
    let dir = std::env::temp_dir().join(format!("provdesk-log-test-{}", std::process::id()));
    log_failure(&dir, "TestProbe", "Could not extract library.dll").unwrap();
    log_failure(&dir, "TestProbe", "Installer exited with code 37").unwrap();
    let file = dir.join("TestProbe-installer.log");
    let log = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
    assert!(log.lines().any(|line| line.ends_with("Could not extract library.dll")));
    assert!(log.lines().any(|line| line.ends_with("Installer exited with code 37")));
}
