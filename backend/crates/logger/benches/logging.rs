use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use torrentino_logger::{Category, Config, Level, LogSink, info, log_rl, trace, warm_up_thread};

const LOCAL_ALLOC_START: u64 = 0;
const LOCAL_ALLOC_STEP: u64 = 1;
const COUNTER_START: u64 = 0;
const COUNTER_STEP: u64 = 1;
const SLOW_SINK_DELAY_MICROS: u64 = 50;
const PERCENT_SCALE: usize = 100;
const MEDIAN_PERCENT: usize = 50;
const P99_PERCENT: usize = 99;
const BATCHES: u64 = 400;
const WARMUP_ITERATIONS: u64 = 256;
const FIXED_POINT_SCALE: u128 = 100;
const SUB_NANOSECOND_DIGITS: usize = 2;
const SIMPLE_LATENCY_ITERATIONS: u64 = 96;
const MIXED_LATENCY_ITERATIONS: u64 = 96;
const DISABLED_LATENCY_ITERATIONS: u64 = 512;
const RATE_LIMITED_ITERATIONS: u64 = 256;
const RATE_LIMIT_PER_SECOND: u64 = 1_000;
const MIXED_FLOAT: f64 = 3.5;
const LATENCY_NAME_WIDTH: usize = 22;
const RECORDS_PER_THREAD: u64 = 100_000;
const FALLBACK_THREADS: usize = 4;
const MAX_THREADS: usize = 8;
const THROUGHPUT_ROUNDS: u64 = 3;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const MIN_ELAPSED_NANOS: u128 = 1;
const ALLOCATION_CALLS: u64 = 100_000;
const MILLI_SCALE: u64 = 1_000;
const ALLOCATION_FRACTION_DIGITS: usize = 3;
const SATURATION_CALLS: u64 = 200_000;
const SATURATION_LIMIT_SECS: u64 = 2;

struct CountingAlloc;

thread_local! {
    static LOCAL_ALLOCS: Cell<u64> = const { Cell::new(LOCAL_ALLOC_START) };
}

fn local_allocs() -> u64 {
    LOCAL_ALLOCS.with(Cell::get)
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = LOCAL_ALLOCS.try_with(|count| count.set(count.get() + LOCAL_ALLOC_STEP));
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let _ = LOCAL_ALLOCS.try_with(|count| count.set(count.get() + LOCAL_ALLOC_STEP));
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = LOCAL_ALLOCS.try_with(|count| count.set(count.get() + LOCAL_ALLOC_STEP));
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAlloc = CountingAlloc;

struct BenchSink;

static SLOW_SINK: AtomicBool = AtomicBool::new(false);
static ACCEPTED: AtomicU64 = AtomicU64::new(COUNTER_START);

impl BenchSink {
    fn set_slow(slow: bool) {
        SLOW_SINK.store(slow, Ordering::Relaxed);
    }
}

impl LogSink for BenchSink {
    fn accept(&mut self, _line: &[u8], _level: Level) -> io::Result<()> {
        if SLOW_SINK.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_micros(SLOW_SINK_DELAY_MICROS));
        }
        ACCEPTED.fetch_add(COUNTER_STEP, Ordering::Relaxed);
        Ok(())
    }
}

const fn percentile(sorted: &[u128], percent: usize) -> u128 {
    let index = (sorted.len() - 1) * percent / PERCENT_SCALE;
    sorted[index]
}

fn latency(name: &str, mut call: impl FnMut(u64), iterations: u64) {
    for index in 0..WARMUP_ITERATIONS {
        call(index);
    }

    let mut samples = Vec::with_capacity(usize::try_from(BATCHES).unwrap());
    for batch in 0..BATCHES {
        let start = Instant::now();
        let base = batch.wrapping_mul(iterations);
        for index in 0..iterations {
            call(base.wrapping_add(index));
        }
        let per_call =
            start.elapsed().as_nanos().saturating_mul(FIXED_POINT_SCALE) / u128::from(iterations);
        samples.push(per_call);
    }

    samples.sort_unstable();
    let p50 = percentile(&samples, MEDIAN_PERCENT);
    let p99 = percentile(&samples, P99_PERCENT);
    let max = samples[samples.len() - 1];
    println!(
        "latency {name:<name_width$} p50 {}.{p50_fraction:0fraction_digits$} ns  \
         p99 {}.{p99_fraction:0fraction_digits$} ns  \
         max {}.{max_fraction:0fraction_digits$} ns",
        p50 / FIXED_POINT_SCALE,
        p99 / FIXED_POINT_SCALE,
        max / FIXED_POINT_SCALE,
        name_width = LATENCY_NAME_WIDTH,
        fraction_digits = SUB_NANOSECOND_DIGITS,
        p50_fraction = p50 % FIXED_POINT_SCALE,
        p99_fraction = p99 % FIXED_POINT_SCALE,
        max_fraction = max % FIXED_POINT_SCALE,
    );
}

fn call_site_latency() {
    println!("\n== call-site latency (release) ==");
    latency(
        "enabled_u64",
        |index| info!(Api, "x={}", black_box(index)),
        SIMPLE_LATENCY_ITERATIONS,
    );
    latency(
        "enabled_mixed",
        |index| {
            info!(
                Api,
                "{} {} {}",
                black_box(index),
                black_box(MIXED_FLOAT),
                black_box("hello world")
            );
        },
        MIXED_LATENCY_ITERATIONS,
    );
    latency(
        "disabled_trace",
        |index| trace!(Api, "x={}", black_box(index)),
        DISABLED_LATENCY_ITERATIONS,
    );
    latency(
        "rate_limited_1k",
        |index| {
            log_rl!(
                Api,
                Level::Info,
                RATE_LIMIT_PER_SECOND,
                "rl {}",
                black_box(index)
            );
        },
        RATE_LIMITED_ITERATIONS,
    );
}

fn multithreaded_throughput() {
    println!("\n== multithreaded enqueue throughput ==");
    let threads = std::thread::available_parallelism()
        .map_or(FALLBACK_THREADS, std::num::NonZeroUsize::get)
        .min(MAX_THREADS);

    for round in 0..THROUGHPUT_ROUNDS {
        let barrier = Arc::new(Barrier::new(threads));
        let start = Instant::now();

        std::thread::scope(|scope| {
            for _ in 0..threads {
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    warm_up_thread().expect("logger initialized");
                    barrier.wait();
                    for index in 0..RECORDS_PER_THREAD {
                        info!(Api, "mt {}", black_box(index));
                    }
                });
            }
        });

        let elapsed = start.elapsed();
        let records = u64::try_from(threads).unwrap() * RECORDS_PER_THREAD;
        let per_second = u128::from(records).saturating_mul(NANOS_PER_SECOND)
            / elapsed.as_nanos().max(MIN_ELAPSED_NANOS);
        println!(
            "threads={threads} round={round} records={records} elapsed={elapsed:?} \
             throughput={per_second} rec/s"
        );
    }
}

fn allocations() {
    println!("\n== call-site allocations ==");

    let before = local_allocs();
    for index in 0..ALLOCATION_CALLS {
        info!(Api, "alloc {}", black_box(index));
    }
    let enabled = local_allocs() - before;

    let before = local_allocs();
    for index in 0..ALLOCATION_CALLS {
        trace!(Api, "alloc {}", black_box(index));
    }
    let disabled = local_allocs() - before;

    let enabled_milli = enabled.saturating_mul(MILLI_SCALE) / ALLOCATION_CALLS;
    println!(
        "enabled  {}.{enabled_fraction:0fraction_digits$} allocs/call over \
         {ALLOCATION_CALLS} calls",
        enabled_milli / MILLI_SCALE,
        fraction_digits = ALLOCATION_FRACTION_DIGITS,
        enabled_fraction = enabled_milli % MILLI_SCALE,
    );
    let disabled_milli = disabled.saturating_mul(MILLI_SCALE) / ALLOCATION_CALLS;
    println!(
        "disabled {}.{disabled_fraction:0fraction_digits$} allocs/call over \
         {ALLOCATION_CALLS} calls",
        disabled_milli / MILLI_SCALE,
        fraction_digits = ALLOCATION_FRACTION_DIGITS,
        disabled_fraction = disabled_milli % MILLI_SCALE,
    );
    assert_eq!(
        enabled, COUNTER_START,
        "enabled log call allocated on the producer"
    );
    assert_eq!(disabled, COUNTER_START, "disabled log call allocated");
}

fn saturation() {
    println!("\n== buffer saturation (lossy backpressure) ==");
    BenchSink::set_slow(true);
    let accepted_before = ACCEPTED.load(Ordering::Relaxed);

    let start = Instant::now();
    for index in 0..SATURATION_CALLS {
        info!(Api, "saturated {}", black_box(index));
    }
    let elapsed = start.elapsed();
    BenchSink::set_slow(false);

    let accepted = ACCEPTED.load(Ordering::Relaxed) - accepted_before;
    let nanos_per_call = elapsed.as_nanos() / u128::from(SATURATION_CALLS);
    println!(
        "producer enqueued {SATURATION_CALLS} records in {} us ({nanos_per_call} ns/call); \
         drain accepted {accepted} before mode switch",
        elapsed.as_micros()
    );

    assert!(
        elapsed < Duration::from_secs(SATURATION_LIMIT_SECS),
        "producer stalled under a slow sink: {elapsed:?}"
    );
}

fn main() {
    let config = Config {
        console: None,
        file: None,
        categories: [Level::Info; Category::COUNT],
        format: "{level} {thread_id} {message}",
        ..Config::default()
    };

    let guard = torrentino_logger::init_with_sink(&config, BenchSink).expect("first init");
    warm_up_thread().expect("logger initialized");

    call_site_latency();
    multithreaded_throughput();
    allocations();
    saturation();

    guard.shutdown();
    println!("\ndone");
}
