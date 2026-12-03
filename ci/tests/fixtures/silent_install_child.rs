use std::{env, fs, path::PathBuf, thread, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args != ["--silent-install", "--install-service"] {
        return Err(format!("Unexpected installation arguments: {args:?}").into());
    }
    let state = PathBuf::from(env::var("PROVDESK_TEST_STATE")?);
    let code: i32 = env::var("PROVDESK_TEST_EXIT")?.parse()?;
    fs::write(state.join("started"), args.join(" "))?;
    thread::sleep(Duration::from_millis(350));
    let version = env::var("PROVDESK_TEST_VERSION").unwrap_or_default();
    if code == 0 && !version.is_empty() {
        fs::write(state.join("installed-version"), version)?;
    }
    fs::write(state.join("finished"), code.to_string())?;
    std::process::exit(code);
}
