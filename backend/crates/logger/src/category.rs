use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use ticklog::Level;

const AUTH_INDEX: usize = 0;
const CACHE_INDEX: usize = 1;
const API_INDEX: usize = 2;
const STREAMING_INDEX: usize = 3;
const LIFECYCLE_INDEX: usize = 4;

const ERROR_CODE: u8 = 1;
const WARN_CODE: u8 = 2;
const INFO_CODE: u8 = 3;
const DEBUG_CODE: u8 = 4;
const TRACE_CODE: u8 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Category {
    Auth,
    Cache,
    Api,
    Streaming,
    Lifecycle,
}

impl Category {
    pub const COUNT: usize = 5;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Auth,
        Self::Cache,
        Self::Api,
        Self::Streaming,
        Self::Lifecycle,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Auth => AUTH_INDEX,
            Self::Cache => CACHE_INDEX,
            Self::Api => API_INDEX,
            Self::Streaming => STREAMING_INDEX,
            Self::Lifecycle => LIFECYCLE_INDEX,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Cache => "cache",
            Self::Api => "api",
            Self::Streaming => "streaming",
            Self::Lifecycle => "lifecycle",
        }
    }

    #[must_use]
    #[inline]
    pub fn level(self) -> Level {
        level_from_code(LEVELS[self.index()].load(Ordering::Relaxed))
    }

    pub fn set_level(self, level: Level) {
        LEVELS[self.index()].store(level_code(level), Ordering::Relaxed);
    }

    #[inline]
    pub fn is_enabled(self, level: Level) -> bool {
        ACTIVE.load(Ordering::Acquire)
            && level_code(level) <= LEVELS[self.index()].load(Ordering::Relaxed)
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::Release);
}

static LEVELS: [AtomicU8; Category::COUNT] =
    [const { AtomicU8::new(level_code(Level::Info)) }; Category::COUNT];

const fn level_code(level: Level) -> u8 {
    match level {
        Level::Error => ERROR_CODE,
        Level::Warn => WARN_CODE,
        Level::Info => INFO_CODE,
        Level::Debug => DEBUG_CODE,
        Level::Trace => TRACE_CODE,
    }
}

const fn level_from_code(code: u8) -> Level {
    match code {
        ERROR_CODE => Level::Error,
        WARN_CODE => Level::Warn,
        INFO_CODE => Level::Info,
        DEBUG_CODE => Level::Debug,
        _ => Level::Trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_matches_all() {
        for (index, category) in Category::ALL.into_iter().enumerate() {
            assert_eq!(category.index(), index);
        }
    }

    #[test]
    fn labels_are_unique() {
        let mut labels: Vec<&str> = Category::ALL.iter().map(|c| c.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), Category::COUNT);
    }

    #[test]
    fn default_and_runtime_filtering() {
        let category = Category::Api;
        set_active(false);
        assert!(!category.is_enabled(Level::Error));

        set_active(true);
        category.set_level(Level::Info);
        assert!(category.is_enabled(Level::Error));
        assert!(category.is_enabled(Level::Info));
        assert!(!category.is_enabled(Level::Debug));

        category.set_level(Level::Trace);
        assert!(category.is_enabled(Level::Trace));
        assert_eq!(category.level(), Level::Trace);

        category.set_level(Level::Info);
        set_active(false);
    }
}
