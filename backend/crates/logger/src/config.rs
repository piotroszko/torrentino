use std::io;
use std::path::PathBuf;

use ticklog::{ColorMode, ConsoleSink, FanOut, Level, LogSink, LogSinkExt};

use crate::InitError;
use crate::category::Category;
use crate::sink::RotatingSink;
const DEFAULT_LOG_DIRECTORY: &str = "logs";
const DEFAULT_FILE_PREFIX: &str = "torrentino";
const DEFAULT_MAX_FILE_BYTES: u64 = 16 * 1_024 * 1_024;
const DEFAULT_MAX_FILES: usize = 5;
const DEFAULT_BUFFER_BYTES: usize = 64 * 1_024;
const UTC_OFFSET_SECONDS: i32 = 0;
const MINIMUM_BUFFER_BYTES: usize = 1;

pub const DEFAULT_FORMAT: &str = "{timestamp} {level:>5} {thread_id:>5} {file}:{line} {message}";

#[derive(Clone, Debug)]
pub struct ConsoleConfig {
    pub level: Level,
    pub color: ColorMode,
}

impl Default for ConsoleConfig {
    fn default() -> Self {
        Self {
            level: Level::Info,
            color: ColorMode::Auto,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileConfig {
    pub level: Level,
    pub directory: PathBuf,
    pub prefix: String,
    pub max_bytes: u64,
    pub max_files: usize,
    pub buffer_bytes: usize,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            level: Level::Trace,
            directory: PathBuf::from(DEFAULT_LOG_DIRECTORY),
            prefix: String::from(DEFAULT_FILE_PREFIX),
            max_bytes: DEFAULT_MAX_FILE_BYTES,
            max_files: DEFAULT_MAX_FILES,
            buffer_bytes: DEFAULT_BUFFER_BYTES,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub console: Option<ConsoleConfig>,
    pub file: Option<FileConfig>,
    pub categories: [Level; Category::COUNT],
    pub format: &'static str,
    pub timezone_offset: i32,
    pub drain_affinity: Option<Vec<usize>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            console: Some(ConsoleConfig::default()),
            file: Some(FileConfig::default()),

            categories: [Level::Info; Category::COUNT],
            format: DEFAULT_FORMAT,
            timezone_offset: UTC_OFFSET_SECONDS,
            drain_affinity: None,
        }
    }
}

impl Config {
    pub(crate) fn build_sink(&self) -> Result<Box<dyn LogSink>, InitError> {
        let mut sinks = FanOut::new();

        if let Some(console) = &self.console {
            sinks = sinks.add(
                ConsoleSink::stdout()
                    .with_color(console.color)
                    .with_max_level(console.level),
            );
        }

        if let Some(file) = &self.file {
            sinks = sinks.add(RotatingSink::open(file)?.with_max_level(file.level));
        }

        Ok(Box::new(sinks))
    }

    pub(crate) fn widen_sinks(&mut self, level: Level) {
        if let Some(console) = self.console.as_mut() {
            console.level = console.level.max(level);
        }
        if let Some(file) = self.file.as_mut() {
            file.level = file.level.max(level);
        }
    }
}

pub fn validate_buffer(buffer_bytes: usize) -> io::Result<()> {
    if buffer_bytes < MINIMUM_BUFFER_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "log buffer must be non-zero",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const EMPTY_BUFFER_BYTES: usize = 0;

    #[test]
    fn defaults_disable_verbose_logging() {
        let config = Config::default();
        assert!(config.categories.iter().all(|level| *level == Level::Info));
        assert!(config.file.is_some());
        assert!(config.console.is_some());
    }

    #[test]
    fn default_format_has_required_fields() {
        for field in ["{timestamp}", "{level", "{thread_id", "{message}"] {
            assert!(DEFAULT_FORMAT.contains(field), "missing {field}");
        }
    }

    #[test]
    fn zero_buffer_is_rejected() {
        assert!(validate_buffer(EMPTY_BUFFER_BYTES).is_err());
        assert!(validate_buffer(MINIMUM_BUFFER_BYTES).is_ok());
    }
}
