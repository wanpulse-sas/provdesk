use windows::{
    core::{Owned, Result, HSTRING, PCWSTR},
    Win32::System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Services::{OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS},
    },
};

pub(super) fn parent_pid() -> Result<u32> {
    let pid = std::process::id();
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(*snapshot, &mut entry)?;
        while entry.th32ProcessID != pid {
            Process32NextW(*snapshot, &mut entry)?;
        }
        Ok(entry.th32ParentProcessID)
    }
}

pub(super) fn verify_service(name: &str) -> Result<()> {
    // A demand-start ProVdesk service can legitimately be stopped.
    unsafe {
        let manager = Owned::new(OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_CONNECT,
        )?);
        let _service = Owned::new(OpenServiceW(
            *manager,
            &HSTRING::from(name),
            SERVICE_QUERY_STATUS,
        )?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_current_parent_and_confirms_service_registration() {
        let parent = parent_pid().unwrap();
        assert_ne!(parent, 0);
        assert_ne!(parent, std::process::id());
        verify_service("EventLog").unwrap();
        assert!(verify_service("ProVdesk-nonexistent-service-for-tests").is_err());
    }
}
