mod category;
mod config;
mod filter;
mod header;
mod macros;
mod rate;
mod sink;
mod stats;

use std::error::Error;
use std::fmt;
use std::io;

pub use category::Category;
pub use config::{Config, ConsoleConfig, DEFAULT_FORMAT, FileConfig};
pub use filter::{LOG_FILTER_ENV, LogFilter, env_log_filter};
pub use header::run_header;
pub use rate::RateLimit;
pub use stats::{Stats, stats};
pub use ticklog::{ColorMode, Level, LogSink};

#[derive(Debug)]
pub enum InitError {
    Io(io::Error),

    Ticklog(ticklog::TicklogError),
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "log destination setup failed: {e}"),
            Self::Ticklog(e) => write!(f, "log subsystem setup failed: {e}"),
        }
    }
}

impl Error for InitError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Ticklog(e) => Some(e),
        }
    }
}

impl From<io::Error> for InitError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ticklog::TicklogError> for InitError {
    fn from(error: ticklog::TicklogError) -> Self {
        Self::Ticklog(error)
    }
}

pub struct LogGuard {
    _inner: ticklog::Guard,
}

impl LogGuard {
    pub fn shutdown(self) {
        drop(self);
    }
}

impl Drop for LogGuard {
    fn drop(&mut self) {
        category::set_active(false);
    }
}

/// # Errors
///
/// Returns [`InitError`] if a destination cannot be opened or logging was
/// already initialized in this process.
pub fn init(config: Config) -> Result<LogGuard, InitError> {
    let filter = env_log_filter();
    let config = filter.apply_to(config);
    let sink = config.build_sink()?;
    init_boxed(&config, &filter, sink)
}

/// # Errors
///
/// Returns [`InitError`] if the drain thread cannot start, the format is
/// invalid, or logging was already initialized in this process.
pub fn init_with_sink(config: &Config, sink: impl LogSink) -> Result<LogGuard, InitError> {
    let filter = env_log_filter();
    let config = filter.apply_to(config.clone());
    init_boxed(&config, &filter, Box::new(sink))
}

fn init_boxed(
    config: &Config,
    filter: &LogFilter,
    sink: Box<dyn LogSink>,
) -> Result<LogGuard, InitError> {
    for (category, level) in Category::ALL.into_iter().zip(config.categories) {
        category.set_level(level);
    }

    let inner = ticklog::__private::__configure_rt(
        sink,
        config.timezone_offset,
        config.drain_affinity.clone(),
        config.format,
    )?;

    ticklog::warm_up()?;
    rate::warm_up();
    category::set_active(true);
    filter.report_ignored();

    Ok(LogGuard { _inner: inner })
}

/// # Errors
///
/// Returns [`InitError`] if logging has not been initialized.
pub fn warm_up_thread() -> Result<(), InitError> {
    ticklog::warm_up().map_err(InitError::from)
}

#[doc(hidden)]
pub mod __private {
    pub use ticklog::__private::{BASE_RECORD_SIZE, LoggableArgs, check_fmt, dispatch};
    pub use ticklog::__ticklog_cons;
    pub use ticklog::Backpressure;
    pub const ARG_COUNT_ZERO_U8: u8 = 0;
    pub const ARG_COUNT_STEP_U8: u8 = 1;
    pub const ARG_COUNT_ZERO_USIZE: usize = 0;
    pub const ARG_COUNT_STEP_USIZE: usize = 1;
    pub const ARG_TAG_START: usize = 0;
}
