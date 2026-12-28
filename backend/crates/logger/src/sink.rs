use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ticklog::{Level, LogSink};

use crate::config::{FileConfig, validate_buffer};
const LOG_EXTENSION: &str = "log";
const EXTENSION_SEPARATOR: char = '.';
const ARCHIVE_SEPARATOR: u8 = b'-';
const ARCHIVE_SEPARATOR_LEN: usize = 1;
const ARCHIVE_TIMESTAMP_DIGITS: usize = 13;
const ARCHIVE_SEQUENCE_DIGITS: usize = 4;
const ARCHIVE_SEQUENCE_INCREMENT: u64 = 1;
const INITIAL_SEQUENCE: u64 = 0;
const EMPTY_FILE_BYTES: u64 = 0;
const ROTATION_DISABLED_BYTES: u64 = 0;
const EPOCH_MILLIS: u128 = 0;
const LINE_TERMINATOR: &[u8] = b"\n";
const LINE_TERMINATOR_LEN: usize = 1;

pub struct RotatingSink {
    directory: PathBuf,
    prefix: String,
    max_bytes: u64,
    max_files: usize,
    buffer: Vec<u8>,
    buffer_capacity: usize,
    file: File,
    active_path: PathBuf,
    active_bytes: u64,
    sequence: u64,
}

impl RotatingSink {
    pub(crate) fn open(config: &FileConfig) -> io::Result<Self> {
        validate_buffer(config.buffer_bytes)?;
        fs::create_dir_all(&config.directory)?;

        let active_path = config
            .directory
            .join(format!("{}.{}", config.prefix, LOG_EXTENSION));
        let file = open_append(&active_path)?;
        let active_bytes = file.metadata()?.len();

        let mut sink = Self {
            directory: config.directory.clone(),
            prefix: config.prefix.clone(),
            max_bytes: config.max_bytes,
            max_files: config.max_files,
            buffer: Vec::with_capacity(config.buffer_bytes),
            buffer_capacity: config.buffer_bytes,
            file,
            active_path,
            active_bytes,
            sequence: INITIAL_SEQUENCE,
        };

        if sink.max_bytes != ROTATION_DISABLED_BYTES && sink.active_bytes >= sink.max_bytes {
            sink.rotate()?;
        } else {
            sink.prune()?;
        }

        Ok(sink)
    }

    fn flush_buffer(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        if self.max_bytes != ROTATION_DISABLED_BYTES
            && self.active_bytes != EMPTY_FILE_BYTES
            && self
                .active_bytes
                .saturating_add(bytes_u64(self.buffer.len()))
                > self.max_bytes
        {
            self.rotate()?;
        }

        self.file.write_all(&self.buffer)?;
        self.active_bytes = self
            .active_bytes
            .saturating_add(bytes_u64(self.buffer.len()));
        self.buffer.clear();
        Ok(())
    }

    fn append_record(&mut self, line: &[u8]) {
        self.buffer.extend_from_slice(line);
        self.buffer.extend_from_slice(LINE_TERMINATOR);
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        let archive = self.next_archive_path();
        fs::rename(&self.active_path, archive)?;

        self.file = open_append(&self.active_path)?;
        self.active_bytes = EMPTY_FILE_BYTES;
        self.prune()
    }

    fn next_archive_path(&mut self) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(EPOCH_MILLIS, |elapsed| elapsed.as_millis());

        let mut name = String::new();
        loop {
            self.sequence = self.sequence.wrapping_add(ARCHIVE_SEQUENCE_INCREMENT);
            name.clear();
            let _ = write!(
                name,
                "{}-{stamp:0timestamp_width$}-{sequence:0sequence_width$}.{}",
                self.prefix,
                LOG_EXTENSION,
                timestamp_width = ARCHIVE_TIMESTAMP_DIGITS,
                sequence_width = ARCHIVE_SEQUENCE_DIGITS,
                sequence = self.sequence,
            );
            let candidate = self.directory.join(&name);
            if !candidate.exists() {
                return candidate;
            }
        }
    }

    fn prune(&self) -> io::Result<()> {
        let mut archives = self.archives()?;
        archives.sort();
        let excess = archives.len().saturating_sub(self.max_files);
        for path in archives.into_iter().take(excess) {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn archives(&self) -> io::Result<Vec<PathBuf>> {
        let mut archives = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if Self::is_archive(name, &self.prefix) {
                archives.push(path);
            }
        }
        Ok(archives)
    }

    fn is_archive(name: &str, prefix: &str) -> bool {
        let log_extension = name
            .rsplit_once(EXTENSION_SEPARATOR)
            .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case(LOG_EXTENSION));
        name.len() > prefix.len() + ARCHIVE_SEPARATOR_LEN
            && name.starts_with(prefix)
            && name.as_bytes()[prefix.len()] == ARCHIVE_SEPARATOR
            && log_extension
    }
}

impl LogSink for RotatingSink {
    fn accept(&mut self, line: &[u8], _level: Level) -> io::Result<()> {
        let needed = line.len().saturating_add(LINE_TERMINATOR_LEN);

        if !self.buffer.is_empty()
            && self.buffer.len().saturating_add(needed) > self.buffer_capacity
        {
            self.flush_buffer()?;
        }

        self.append_record(line);

        if needed > self.buffer_capacity {
            self.flush_buffer()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_buffer()?;
        self.file.flush()
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn bytes_u64(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    const TEST_DIR_PREFIX: &str = "torrentino-log-test";
    const TEST_PREFIX: &str = "test";
    const TEST_MAX_BYTES: u64 = 64;
    const TEST_RETAINED_FILES: usize = 2;
    const TEST_BUFFER_BYTES: usize = 64;
    const TEST_WRITES: usize = 20;
    const TEST_LINE: &[u8] = b"0123456789abcdef0123456789abcdef";
    const NEXT_DIR_START: u64 = 0;
    const NEXT_DIR_INCREMENT: u64 = 1;
    const ACTIVE_FILE_NAME: &str = "test.log";
    const BEFORE_CONTENT: &[u8] = b"before\n";
    const AFTER_LINE: &[u8] = b"after";
    const BEFORE_TEXT: &str = "before\n";
    const AFTER_TEXT: &str = "after\n";
    const EMPTY_LOG_CONTENTS: &str = "";

    static NEXT_DIR: AtomicU64 = AtomicU64::new(NEXT_DIR_START);

    fn temp_config(tag: &str) -> FileConfig {
        let id = NEXT_DIR.fetch_add(NEXT_DIR_INCREMENT, Ordering::Relaxed);
        FileConfig {
            directory: std::env::temp_dir().join(format!(
                "{}-{}-{tag}-{id}",
                TEST_DIR_PREFIX,
                std::process::id()
            )),
            prefix: String::from(TEST_PREFIX),
            max_bytes: TEST_MAX_BYTES,
            max_files: TEST_RETAINED_FILES,
            buffer_bytes: TEST_BUFFER_BYTES,
            ..FileConfig::default()
        }
    }

    fn archive_count(dir: &Path) -> usize {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                RotatingSink::is_archive(&entry.file_name().to_string_lossy(), TEST_PREFIX)
            })
            .count()
    }

    #[test]
    fn rotates_and_retains_bounded_archives() {
        let config = temp_config("rotate");
        let dir = config.directory.clone();
        let mut sink = RotatingSink::open(&config).unwrap();

        for _ in 0..TEST_WRITES {
            sink.accept(TEST_LINE, Level::Info).unwrap();
        }
        sink.flush().unwrap();

        assert!(
            archive_count(&dir) <= TEST_RETAINED_FILES,
            "retention exceeded"
        );
        let active = fs::read_to_string(dir.join(ACTIVE_FILE_NAME)).unwrap();
        assert_ne!(active, EMPTY_LOG_CONTENTS);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn appends_to_existing_active_file() {
        let config = temp_config("append");
        let dir = config.directory.clone();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(ACTIVE_FILE_NAME), BEFORE_CONTENT).unwrap();

        let mut sink = RotatingSink::open(&config).unwrap();
        sink.accept(AFTER_LINE, Level::Info).unwrap();
        sink.flush().unwrap();

        let contents = fs::read_to_string(dir.join(ACTIVE_FILE_NAME)).unwrap();
        assert!(contents.starts_with(BEFORE_TEXT));
        assert!(contents.ends_with(AFTER_TEXT));

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tiny_buffer_writes_each_record_with_its_terminator_immediately() {
        let config = FileConfig {
            buffer_bytes: 1,
            max_bytes: ROTATION_DISABLED_BYTES,
            ..temp_config("tiny")
        };
        let dir = config.directory.clone();
        let mut sink = RotatingSink::open(&config).unwrap();

        sink.accept(b"first", Level::Info).unwrap();
        sink.accept(b"second", Level::Info).unwrap();

        let contents = fs::read(dir.join(ACTIVE_FILE_NAME)).unwrap();
        assert_eq!(contents, b"first\nsecond\n");

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn record_larger_than_buffer_is_written_whole() {
        let config = FileConfig {
            buffer_bytes: 4,
            max_bytes: ROTATION_DISABLED_BYTES,
            ..temp_config("oversized")
        };
        let dir = config.directory.clone();
        let mut sink = RotatingSink::open(&config).unwrap();

        sink.accept(b"0123456789", Level::Info).unwrap();

        let contents = fs::read(dir.join(ACTIVE_FILE_NAME)).unwrap();
        assert_eq!(contents, b"0123456789\n");

        fs::remove_dir_all(dir).unwrap();
    }
}
