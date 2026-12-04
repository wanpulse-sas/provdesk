use std::{env, fs, path::PathBuf, thread, time::Duration};

#[allow(dead_code)]
#[path = "../../../src/platform/windows/silent_install/payload.rs"]
mod payload;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args != ["--silent-install", "--install-service"] {
        return Err(format!("Unexpected installation arguments: {args:?}").into());
    }
    let state = PathBuf::from(env::var("PROVDESK_TEST_STATE")?);
    let mut code: i32 = env::var("PROVDESK_TEST_EXIT")?.parse()?;
    fs::write(state.join("started"), args.join(" "))?;
    thread::sleep(Duration::from_millis(350));
    if let Ok(mode) = env::var("PROVDESK_TEST_SERVICE_MODE") {
        let installed = env::current_exe()?;
        let command = PathBuf::from(format!(r#""{}" {mode}"#, installed.display()));
        if code == 0 && !payload::matches_service_command(&command, &installed) {
            code = 1;
        }
    }
    let version = env::var("PROVDESK_TEST_VERSION").unwrap_or_default();
    if code == 0 && !version.is_empty() {
        fs::write(state.join("installed-version"), version)?;
    }
    fs::write(state.join("finished"), code.to_string())?;
    std::process::exit(code);
}
