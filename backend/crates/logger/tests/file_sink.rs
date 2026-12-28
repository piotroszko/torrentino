use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use torrentino_logger::{Config, DEFAULT_FORMAT, FileConfig, Level};
const NEXT_DIR_START: u64 = 0;
const NEXT_DIR_INCREMENT: u64 = 1;
const TEST_DIR_PREFIX: &str = "torrentino-log-file-sink";
const TEST_PREFIX: &str = "torrentino-test";
const TEST_MAX_BYTES: u64 = 1_024 * 1_024;
const TEST_MAX_FILES: usize = 3;
const TEST_BUFFER_BYTES: usize = 4_096;
const PAYLOAD: u64 = 42;
const ACTIVE_FILE_NAME: &str = "torrentino-test.log";

static NEXT_DIR: AtomicU64 = AtomicU64::new(NEXT_DIR_START);

#[test]
fn writes_to_rotating_file_and_flushes_on_shutdown() {
    let id = NEXT_DIR.fetch_add(NEXT_DIR_INCREMENT, Ordering::Relaxed);
    let directory: PathBuf =
        std::env::temp_dir().join(format!("{}-{}-{id}", TEST_DIR_PREFIX, std::process::id()));
    let config = Config {
        console: None,
        file: Some(FileConfig {
            level: Level::Trace,
            directory: directory.clone(),
            prefix: String::from(TEST_PREFIX),
            max_bytes: TEST_MAX_BYTES,
            max_files: TEST_MAX_FILES,
            buffer_bytes: TEST_BUFFER_BYTES,
        }),
        format: DEFAULT_FORMAT,
        ..Config::default()
    };

    let guard = torrentino_logger::init(config).expect("file logger initializes");
    torrentino_logger::info!(Auth, "file sink {}", PAYLOAD);
    guard.shutdown();

    let contents = fs::read_to_string(directory.join(ACTIVE_FILE_NAME)).unwrap();
    let expected_message = format!("[auth] file sink {PAYLOAD}");
    assert!(contents.contains(&expected_message), "{contents}");
    assert!(contents.contains("INFO"), "{contents}");
    assert!(contents.contains("ThreadId("), "{contents}");
    assert!(contents.contains("file_sink.rs"), "{contents}");
    assert!(contents.ends_with('\n'), "{contents}");

    fs::remove_dir_all(directory).unwrap();
}
