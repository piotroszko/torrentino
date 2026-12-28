mod comments;
mod policy;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

fn main() {
    if let Err(error) = run() {
        eprintln!("repo-check: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("could not locate backend root")?
        .to_path_buf();
    let clippy = run_command(&root, "cargo", &["clippy", "--workspace", "--all-targets"])?;
    exit_if_failed(clippy);
    policy::check(&root)
}

fn run_command(root: &Path, program: &str, arguments: &[&str]) -> std::io::Result<ExitStatus> {
    Command::new(program)
        .current_dir(root)
        .args(arguments)
        .status()
}

fn exit_if_failed(status: ExitStatus) {
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}
