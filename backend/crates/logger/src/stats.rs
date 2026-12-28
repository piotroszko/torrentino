use std::sync::atomic::{AtomicU64, Ordering};
const NO_DROPS: u64 = 0;
const DROP_INCREMENT: u64 = 1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    pub rate_limited: u64,
}

pub fn stats() -> Stats {
    Stats {
        rate_limited: RATE_LIMITED.load(Ordering::Relaxed),
    }
}

static RATE_LIMITED: AtomicU64 = AtomicU64::new(NO_DROPS);

#[inline(never)]
pub fn record_rate_limited() {
    RATE_LIMITED.fetch_add(DROP_INCREMENT, Ordering::Relaxed);
}
