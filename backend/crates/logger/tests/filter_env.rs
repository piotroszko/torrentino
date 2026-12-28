use std::io;
use std::process::Command;
use std::sync::mpsc::{Sender, channel};

use torrentino_logger::{Category, Config, Level, LogSink, run_header};
const CHILD_TEST: &str = "env_filter_child_probe";
const FILTER_SPEC: &str = "auth=trace,cache=error";
const CHILD_SUBSYSTEM: &str = "filter-child";

struct ChannelSink(Sender<String>);

impl LogSink for ChannelSink {
    fn accept(&mut self, line: &[u8], _level: Level) -> io::Result<()> {
        let _ = self.0.send(String::from_utf8_lossy(line).into_owned());
        Ok(())
    }
}

#[test]
fn log_filter_env_is_applied_at_init() {
    let exe = std::env::current_exe().expect("test binary path");
    let output = Command::new(exe)
        .args(["--exact", CHILD_TEST, "--ignored", "--nocapture"])
        .env("LOG_FILTER", FILTER_SPEC)
        .env("DATABASE_URL", "secret-database-url")
        .output()
        .expect("spawn child test");

    assert!(
        output.status.success(),
        "child failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "spawned by log_filter_env_is_applied_at_init"]
fn env_filter_child_probe() {
    let (sender, receiver) = channel();
    let config = Config {
        console: None,
        file: None,
        ..Config::default()
    };
    let guard =
        torrentino_logger::init_with_sink(&config, ChannelSink(sender)).expect("child logger init");

    assert_eq!(Category::Auth.level(), Level::Trace);
    assert_eq!(Category::Cache.level(), Level::Error);
    assert_eq!(Category::Api.level(), Level::Info);

    run_header(CHILD_SUBSYSTEM);
    guard.shutdown();

    let lines: Vec<String> = receiver.try_iter().collect();
    let header = lines.join("\n");
    assert!(header.contains("run start"), "{header}");
    assert!(header.contains(CHILD_SUBSYSTEM), "{header}");
    assert!(
        header.contains(&format!("LOG_FILTER={FILTER_SPEC}")),
        "run header dropped the filter snapshot: {header}"
    );
    assert!(!header.contains("DATABASE_URL"), "{header}");
    assert!(!header.contains("secret-database-url"), "{header}");
}
