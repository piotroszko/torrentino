use std::sync::LazyLock;
use std::time::Instant;

use std::sync::atomic::{AtomicU64, Ordering};

use crate::stats;
const MILLIS_PER_SECOND: u64 = 1_000;
const ZERO_PER_SECOND: u64 = 0;
const DISABLED_INTERVAL_MS: u64 = u64::MAX;

const NEVER: u64 = u64::MAX;

#[repr(align(64))]
struct CacheLine<T>(T);

impl<T> core::ops::Deref for CacheLine<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

pub struct RateLimit {
    interval_ms: u64,
    last_ms: CacheLine<AtomicU64>,
}

impl RateLimit {
    #[must_use]
    pub const fn new(per_second: u64) -> Self {
        let interval_ms = if per_second == ZERO_PER_SECOND {
            DISABLED_INTERVAL_MS
        } else {
            MILLIS_PER_SECOND.div_ceil(per_second)
        };
        Self {
            interval_ms,
            last_ms: CacheLine(AtomicU64::new(NEVER)),
        }
    }

    #[inline]
    pub fn allow(&self) -> bool {
        if self.interval_ms == DISABLED_INTERVAL_MS {
            stats::record_rate_limited();
            return false;
        }

        let now = now_ms();
        let last = self.last_ms.load(Ordering::Relaxed);
        if last == NEVER {
            if self
                .last_ms
                .compare_exchange(NEVER, now, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                return true;
            }
            stats::record_rate_limited();
            return false;
        }
        if now.wrapping_sub(last) < self.interval_ms {
            stats::record_rate_limited();
            return false;
        }
        if self
            .last_ms
            .compare_exchange_weak(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            true
        } else {
            stats::record_rate_limited();
            false
        }
    }
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

#[inline]
fn now_ms() -> u64 {
    u64::try_from(START.elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub fn warm_up() {
    LazyLock::force(&START);
}

#[cfg(test)]
mod tests {
    const ONE_PER_SECOND: u64 = 1;
    const THREE_PER_SECOND: u64 = 3;
    const THOUSAND_PER_SECOND: u64 = 1_000;
    const THREE_PER_SECOND_INTERVAL_MS: u64 = 334;
    const MINIMUM_INTERVAL_MS: u64 = 1;

    use super::*;

    #[test]
    fn interval_rounds_up() {
        assert_eq!(
            RateLimit::new(ONE_PER_SECOND).interval_ms,
            MILLIS_PER_SECOND
        );
        assert_eq!(
            RateLimit::new(THREE_PER_SECOND).interval_ms,
            THREE_PER_SECOND_INTERVAL_MS
        );
        assert_eq!(
            RateLimit::new(THOUSAND_PER_SECOND).interval_ms,
            MINIMUM_INTERVAL_MS
        );
        assert_eq!(RateLimit::new(ZERO_PER_SECOND).interval_ms, NEVER);
    }

    #[test]
    fn one_per_second_allows_once() {
        let gate = RateLimit::new(ONE_PER_SECOND);
        assert!(gate.allow());
        assert!(!gate.allow());
        assert!(!gate.allow());
    }

    #[test]
    fn zero_per_second_suppresses_all() {
        let gate = RateLimit::new(ZERO_PER_SECOND);
        assert!(!gate.allow());
        assert!(!gate.allow());
    }
}
