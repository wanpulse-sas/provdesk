use hbb_common::{
    anyhow::Context,
    log,
    sysinfo::{Pid, ProcessRefreshKind, System},
    ResultType,
};
use std::{
    fmt::Display,
    path::{Path, PathBuf},
};
use windows_service::{
    service::ServiceAccess,
    service_manager::{ServiceManager, ServiceManagerAccess},
};

mod payload;

pub(super) fn requested() -> bool {
    option_env!("RUSTDESK_APP_NAME") == Some("ProVdesk")
        && std::env::args_os()
            .nth(1)
            .is_some_and(|arg| arg == "--silent-install")
}

pub(crate) fn report_failure(reason: impl Display) {
    if requested() {
        fail(reason);
    }
}

fn fail(reason: impl Display) -> ! {
    let _logger = hbb_common::init_log(false, "silent-install");
    log::error!("Silent installation failed: {reason}");
    eprintln!("Silent installation failed: {reason}");
    log::logger().flush();
    std::process::exit(1)
}

pub(super) fn cleanup_filter(pid: u32) -> String {
    let parent = requested().then(|| {
        parent_pid().unwrap_or_else(|| fail("Windows did not report the installer parent process"))
    });
    payload::cleanup_filter(pid, parent)
}

fn parent_pid() -> Option<u32> {
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    system.refresh_process_specifics(pid, ProcessRefreshKind::new());
    Some(system.process(pid)?.parent()?.as_u32())
}

pub(super) fn verify(source: &Path, installed: &Path, key: &str, version: &str) -> ResultType<()> {
    let location = super::get_reg_string_of(key, "InstallLocation")?.unwrap_or_default();
    let registered = super::get_reg_string_of(key, "DisplayVersion")?.unwrap_or_default();
    payload::verify(
        source,
        installed,
        Path::new(&location),
        version,
        &registered,
        cfg!(feature = "flutter"),
    )
    .with_context(|| format!("Cannot verify installation of {}", installed.display()))?;
    if std::env::args_os().any(|arg| arg == "--install-service") {
        let command = service_command("ProVdesk")
            .context("Cannot read the installed ProVdesk service configuration")?;
        hbb_common::anyhow::ensure!(
            payload::matches_service_command(&command, installed),
            "Expected ProVdesk service to run '{}' with --service, found '{}'",
            installed.display(),
            command.display()
        );
    }
    Ok(())
}

fn service_command(name: &str) -> windows_service::Result<PathBuf> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = manager.open_service(name, ServiceAccess::QUERY_CONFIG)?;
    // windows-service returns the entire SCM command line in executable_path.
    Ok(service.query_config()?.executable_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_process_parent_and_registered_services_without_starting_them() {
        let parent = parent_pid().unwrap();
        assert_ne!(parent, 0);
        assert_ne!(parent, std::process::id());
        assert!(!service_command("EventLog").unwrap().as_os_str().is_empty());
        assert!(service_command("ProVdesk-nonexistent-service-for-tests").is_err());
    }
}
