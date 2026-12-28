use std::io;
use std::sync::mpsc::{Sender, channel};

use torrentino_logger::{Config, Level, LogSink, run_header};
const SUBSYSTEM: &str = "run-header-test";

struct ChannelSink(Sender<String>);

impl LogSink for ChannelSink {
    fn accept(&mut self, line: &[u8], _level: Level) -> io::Result<()> {
        let _ = self.0.send(String::from_utf8_lossy(line).into_owned());
        Ok(())
    }
}

#[test]
fn run_header_emits_one_record_with_process_facts() {
    let (sender, receiver) = channel();
    let config = Config {
        console: None,
        file: None,
        ..Config::default()
    };
    let guard =
        torrentino_logger::init_with_sink(&config, ChannelSink(sender)).expect("logger init");

    run_header(SUBSYSTEM);
    run_header(SUBSYSTEM);
    guard.shutdown();

    let lines: Vec<String> = receiver.try_iter().collect();
    assert_eq!(lines.len(), 1, "unexpected lines: {lines:?}");

    let line = &lines[0];
    assert!(line.contains("run start"), "{line}");
    assert!(line.contains(&format!("subsystem={SUBSYSTEM}")), "{line}");
    assert!(
        line.contains(&format!("pid={}", std::process::id())),
        "{line}"
    );
    assert!(line.contains("exe="), "{line}");
    assert!(line.contains("env=["), "{line}");
}
