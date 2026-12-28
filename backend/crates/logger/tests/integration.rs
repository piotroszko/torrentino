use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};

use torrentino_logger::{
    Category, Config, Level, LogGuard, LogSink, debug, error, info, log_rl, stats,
};
const BUMP_VALUE: u64 = 7;
const NO_EVALUATIONS: usize = 0;
const EXPECTED_EVALUATIONS: usize = 1;
const RATE_LIMIT_ATTEMPTS: u32 = 10;
const RATE_LIMIT_PER_SECOND: u64 = 1;
const EXPECTED_RATE_LIMITED: u64 = 9;
const EXPECTED_LINES: usize = 3;
const MIN_LINE_FIELDS: usize = 4;
const FIRST_RATE_INDEX: u32 = 0;

struct ChannelSink(Sender<String>);

impl LogSink for ChannelSink {
    fn accept(&mut self, line: &[u8], _level: Level) -> io::Result<()> {
        let _ = self.0.send(String::from_utf8_lossy(line).into_owned());
        Ok(())
    }
}

fn bump(counter: &AtomicUsize) -> u64 {
    counter.fetch_add(1, Ordering::Relaxed);
    BUMP_VALUE
}

#[test]
fn filters_before_argument_evaluation_and_shuts_down_cleanly() {
    let (sender, receiver) = channel();
    let config = test_config();

    let evaluated = AtomicUsize::new(NO_EVALUATIONS);
    info!(Auth, "before init {}", bump(&evaluated));
    assert_eq!(evaluated.load(Ordering::Relaxed), NO_EVALUATIONS);

    let guard: LogGuard =
        torrentino_logger::init_with_sink(&config, ChannelSink(sender)).expect("first init");

    emit_records(&evaluated);
    assert_rate_limited();

    guard.shutdown();
    info!(Auth, "after shutdown {}", bump(&evaluated));

    assert_eq!(
        evaluated.load(Ordering::Relaxed),
        EXPECTED_EVALUATIONS,
        "filtered arguments were evaluated"
    );

    let lines: Vec<String> = receiver.try_iter().collect();
    assert_eq!(lines.len(), EXPECTED_LINES, "unexpected lines: {lines:?}");
    assert_line_contents(&lines);
    assert_line_fields(&lines);
}

fn test_config() -> Config {
    let mut config = Config {
        console: None,
        file: None,
        format: "{level} {thread_id} {file}:{line} {message}",
        categories: [Level::Warn; Category::COUNT],
        ..Config::default()
    };
    config.categories[Category::Auth.index()] = Level::Info;
    config
}

fn emit_records(evaluated: &AtomicUsize) {
    info!(Auth, "heap value {}", bump(evaluated));
    info!(Cache, "filtered {}", bump(evaluated));
    debug!(Auth, "filtered {}", bump(evaluated));
    error!(Cache, "mapping failed");
}

fn assert_rate_limited() {
    let before_rate = stats().rate_limited;
    for index in 0..RATE_LIMIT_ATTEMPTS {
        log_rl!(Auth, Level::Info, RATE_LIMIT_PER_SECOND, "repeat {}", index);
    }
    let after_rate = stats().rate_limited;
    assert!(
        after_rate >= before_rate + EXPECTED_RATE_LIMITED,
        "rate limiter should drop {EXPECTED_RATE_LIMITED} of {RATE_LIMIT_ATTEMPTS} records",
    );
}

fn assert_line_contents(lines: &[String]) {
    assert!(lines[0].contains("INFO"), "line: {}", lines[0]);
    assert!(lines[0].contains("[auth]"), "line: {}", lines[0]);
    let heap_message = format!("heap value {BUMP_VALUE}");
    assert!(lines[0].contains(&heap_message), "line: {}", lines[0]);
    assert!(lines[0].contains("integration.rs"), "line: {}", lines[0]);

    assert!(lines[1].contains("ERROR"), "line: {}", lines[1]);
    assert!(lines[1].contains("[cache]"), "line: {}", lines[1]);
    assert!(lines[1].contains("mapping failed"), "line: {}", lines[1]);

    assert!(lines[2].contains("[auth]"), "line: {}", lines[2]);
    let first_rate_message = format!("repeat {FIRST_RATE_INDEX}");
    assert!(lines[2].contains(&first_rate_message), "line: {}", lines[2]);
}

fn assert_line_fields(lines: &[String]) {
    for line in lines {
        let fields: Vec<&str> = line.split_whitespace().collect();
        assert!(fields.len() >= MIN_LINE_FIELDS, "line: {line}");
        assert!(
            fields[1].starts_with("ThreadId("),
            "missing thread id in: {line}"
        );
    }
}
