//! Errors and logging — what formatting a log line costs.
//!
//! Rust's `write!` into a reusable buffer against `DelayedFormat` from
//! `chrono`. The interesting comparison is across the trilogy: this lands
//! slower than C's `snprintf` and C++'s `fmt`.
//!
//! One chapter of the `less_slow.rs` suite. The crate root `less_slow.rs`
//! carries the nightly feature gates and aggregates the Criterion groups.

use criterion::{Criterion, criterion_group};

use chrono::{DateTime, Utc};
use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::panic::Location;

/// Logs a message using `format!` with embedded timestamp formatting.
fn log_format(buffer: &mut String, location: &Location, code: i32, message: &str) -> usize {
    let now: DateTime<Utc> = Utc::now();
    let formatted_time = now.format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let len = buffer.len();
    write!(
        buffer,
        "{} | {}:{} <{:03}> \"{}\"\n",
        formatted_time,
        location.file(),
        location.line(),
        code,
        message
    )
    .ok();
    buffer.len() - len
}

fn benchmark_logs(c: &mut Criterion) {
    fn run_log<F>(name: &str, log_fn: F, c: &mut Criterion)
    where
        F: Fn(&mut String, &Location, i32, &str) -> usize,
    {
        let mut buffer = String::with_capacity(1024);
        let location = Location::caller();
        let errors = vec![
            (1, "Operation not permitted"),
            (12, "Cannot allocate memory"),
            (113, "No route to host"),
        ];
        let mut idx = 0;

        c.bench_function(name, |b| {
            b.iter(|| {
                buffer.clear();
                let (code, message) = errors[idx % 3];
                idx += 1;
                log_fn(&mut buffer, location, code, message);
                black_box(&buffer);
            });
        });
    }

    run_log("log_format", log_format, c);
}

criterion_group!(logs_benchmarks, benchmark_logs);

//? Logs in Rust with `write!` and `DelayedFormat` take __394__ ns,
//? which is slower than the C-native `snprintf` and the `fmt::` library in C++.
