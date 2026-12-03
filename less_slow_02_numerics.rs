//! Numerics — accuracy against efficiency in the standard library.
//!
//! `std::sin` is correctly rounded and slow. A Maclaurin series trades
//! accuracy for speed, dropping `powi` trades more, and the discouraged
//! fast-math intrinsics trade the most — several times faster than the
//! standard call. Unlike C++, Rust scopes relaxed floating point per
//! operation rather than per translation unit.
//!
//! One chapter of the `less_slow.rs` suite. The crate root `less_slow.rs`
//! carries the nightly feature gates and aggregates the Criterion groups.

use criterion::{Criterion, criterion_group};
use std::hint::black_box;

//? Numerical computing is a core subject in high-performance computing (HPC)
//? research and graduate studies, yet its foundational concepts are more
//? accessible than they seem. Let's start with one of the most basic operations
//? — computing the __sine__ of a number.

/// Standard library sine implementation
#[inline(always)]
fn f64_sin(x: f64) -> f64 {
    x.sin()
}

//? Standard C library functions like `sin` and `sinf` are designed for maximum
//? accuracy, often at the cost of performance. We can explore approximations
//? to trade precision for speed.
//?
//? A common approach is using the Taylor-Maclaurin __series__ — a polynomial
//? expansion of a function around a point. By limiting the expansion to a few
//? terms, we can approximate `sin(x)` as:
//?
//?     sin(x) ≈ x - (x^3)/3! + (x^5)/5!
//?
//? This reduces the computational cost but comes with reduced accuracy.
//?
//? More on Taylor series: https://en.wikipedia.org/wiki/Taylor_series

/// Taylor-Maclaurin series approximation using `pow``
#[inline(always)]
fn f64_sin_maclaurin(x: f64) -> f64 {
    x - x.powi(3) / 6.0 + x.powi(5) / 120.0
}

/// Optimized Taylor-Maclaurin series without `pow`
#[inline(always)]
fn f64_sin_maclaurin_powless(x: f64) -> f64 {
    x - (x * x * x) / 6.0 + (x * x * x * x * x) / 120.0
}

/// Fast-math variant using target feature when available
#[inline(always)]
fn f64_sin_maclaurin_fast_math(x: f64) -> f64 {
    x - (x * x * x) / 6.0 + (x * x * x * x * x) / 120.0
}

/// Fast intrinsics variant of Taylor-Maclaurin series
#[inline(always)]
fn f64_sin_maclaurin_intrinsics(x: f64) -> f64 {
    unsafe {
        use std::intrinsics::{fadd_fast, fdiv_fast, fmul_fast, fsub_fast};

        // Calculate x^3
        let x2 = fmul_fast(x, x);
        let x3 = fmul_fast(x2, x);

        // Calculate x^5
        let x4 = fmul_fast(x2, x2);
        let x5 = fmul_fast(x4, x);

        // Calculate terms
        let term1 = fdiv_fast(x3, 6.0);
        let term2 = fdiv_fast(x5, 120.0);

        // Combine terms
        let temp = fsub_fast(x, term1);
        fadd_fast(temp, term2)
    }
}

fn benchmark_sine(c: &mut Criterion) {
    // Generate test values in range [-2π, 2π]
    const PI: f64 = std::f64::consts::PI;
    let inputs: Vec<f64> = (0..1000)
        .map(|i| -2.0 * PI + (4.0 * PI * (i as f64) / 1000.0))
        .collect();

    fn run_sine<F>(name: &str, sine_fn: F, inputs: &[f64], c: &mut Criterion)
    where
        F: Fn(f64) -> f64,
    {
        c.bench_function(name, |b| {
            b.iter(|| {
                for &x in inputs {
                    black_box(sine_fn(black_box(x)));
                }
            })
        });
    }

    run_sine("std::sin", f64_sin, &inputs, c);
    run_sine("maclaurin", f64_sin_maclaurin, &inputs, c);
    run_sine("maclaurin_powless", f64_sin_maclaurin_powless, &inputs, c);
    run_sine(
        "maclaurin_intrinsics",
        f64_sin_maclaurin_intrinsics,
        &inputs,
        c,
    );
}

criterion_group!(sine_benchmarks, benchmark_sine);

//? The results on Apple M2 Pro are:
//?   - `std::sin`: __3.1__ µs
//?   - `maclaurin`: __850__ ns
//?   - `maclaurin_powless`: __800__ ns
//?   - `maclaurin_intrinsics`: __570__ ns
//?
//? Overall, using the discouraged "fast math intrinsics" yielded a __5.4x__ speedup.
