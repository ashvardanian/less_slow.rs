//! Basics — separate the work from the cost of feeding it.

use criterion::{Criterion, Throughput, criterion_group};
use std::hint::black_box;

//? A predictable branch and an unpredictable one can execute the same number
//? of additions. Keep the input values and the number of taken branches fixed
//? so the comparison changes their order alone.

fn next_random(state: &mut u32) -> u32 {
    // Xorshift needs a nonzero seed and produces repeatable benchmark inputs.
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

fn conditional_sum(flags: &[bool], values: &[u32]) -> u64 {
    let mut total = 0;
    for (&take, &value) in flags.iter().zip(values) {
        if take {
            // Keep an observable operation on the taken path so it cannot become a masked add.
            total += u64::from(black_box(value));
        }
    }
    total
}

#[inline(always)]
fn step(value: u32) -> u32 {
    value.rotate_left(7).wrapping_mul(3)
}

#[inline(never)]
fn step_out_of_line(value: u32) -> u32 {
    step(value)
}

fn benchmark_basics(c: &mut Criterion) {
    const COUNT: usize = 4096;
    const SEED: u32 = 0x1234_abcd;
    let mut random_state = SEED;
    let values: Vec<_> = (0..COUNT).map(|_| next_random(&mut random_state)).collect();
    let clustered: Vec<_> = (0..COUNT).map(|index| index < COUNT / 2).collect();
    let mut shuffled = clustered.clone();
    for index in (1..COUNT).rev() {
        shuffled.swap(index, next_random(&mut random_state) as usize % (index + 1));
    }

    let mut branches = c.benchmark_group("01_basics/branches");
    branches.throughput(Throughput::Elements(COUNT as u64));
    for (name, flags) in [("clustered", &clustered), ("shuffled", &shuffled)] {
        branches.bench_function(name, |b| {
            b.iter(|| conditional_sum(black_box(flags), black_box(&values)));
        });
    }
    branches.finish();

    //? Inlining removes the call boundary and lets the compiler optimize the
    //? whole loop at once. Both rows apply the same arithmetic to each input.
    let mut calls = c.benchmark_group("01_basics/calls");
    calls.throughput(Throughput::Elements(COUNT as u64));
    calls.bench_function("inlined", |b| {
        b.iter(|| {
            black_box(&values)
                .iter()
                .copied()
                .map(step)
                .fold(0, u32::wrapping_add)
        });
    });
    calls.bench_function("out_of_line", |b| {
        b.iter(|| {
            black_box(&values)
                .iter()
                .copied()
                .map(step_out_of_line)
                .fold(0, u32::wrapping_add)
        });
    });
    calls.finish();

    //? A cheap loop can spend most of its time generating the input. Compare
    //? precomputed values with the same sequence generated inside the timer.
    let mut inputs = c.benchmark_group("01_basics/inputs");
    inputs.throughput(Throughput::Elements(COUNT as u64));
    inputs.bench_function("precomputed", |b| {
        b.iter(|| {
            black_box(&values)
                .iter()
                .copied()
                .fold(0, u32::wrapping_add)
        });
    });
    inputs.bench_function("generate_inline", |b| {
        b.iter(|| {
            let mut state = black_box(SEED);
            (0..COUNT)
                .map(|_| next_random(&mut state))
                .fold(0, u32::wrapping_add)
        });
    });
    inputs.finish();

    //? push_str can grow an owned String in place. Joining known fragments
    //? can reserve the full output in advance, avoiding intermediate growth.
    let fragments = ["latency", ":", "7", " ", "microseconds"].repeat(32);
    let mut strings = c.benchmark_group("01_basics/strings");
    strings.bench_function("push_str", |b| {
        b.iter(|| {
            let mut result = String::new();
            for fragment in black_box(&fragments) {
                result.push_str(fragment);
            }
            result
        });
    });
    strings.bench_function("join", |b| b.iter(|| black_box(&fragments).join("")));
    strings.finish();
}

criterion_group!(basics_benchmarks, benchmark_basics);
