//! # Less Slow
//!
//! ## Low-level microbenchmarks for building a performance-first mindset
//!
//! This module provides microbenchmarks to build a performance-first mindset.
//! Focus is on tradeoffs of abstractions, covering costs of numerical operations,
//! micro-kernels, parallelism, and more.
//!
//! Key principles are written in Rust but apply universally, and have been reproduced
//! in other languages:
//!
//! - [C++ Benchmarks](https://github.com/ashvardanian/less_slow.cpp)
//! - [Python Benchmarks](https://github.com/ashvardanian/less_slow.py)
//! - [Go Benchmarks](https://github.com/ashvardanian/less_slow.go)
//!
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(internal_features)] // Needed for `core_intrinsics`.
#![feature(coroutines)] // Called `generator` before.
#![feature(coroutine_trait)]
#![feature(stmt_expr_attributes)]
#![feature(core_intrinsics)] // As an alternative to `-ffast-math`.

//! The benchmarks live in numbered chapter modules, ordered outward from the
//! silicon. The numbering is shared with the C++ and Python ports, so `NN`
//! names the same lesson in each:
//!
//!   01  basics         05  abstractions    09  accelerators
//!   02  numerics       06  errors          10  networking
//!   03  memory         07  reflection
//!   04  structures     08  parallelism
//!
//! This file stays the crate root because `#![feature(...)]` gates are
//! crate-level and cannot live in a module. It declares the chapters and
//! aggregates their Criterion groups; there is nothing else here.

use criterion::criterion_main;

#[path = "less_slow_01_basics.rs"]
mod basics;
#[path = "less_slow_02_numerics.rs"]
mod numerics;
#[path = "less_slow_03_memory.rs"]
mod memory;
#[path = "less_slow_04_structures.rs"]
mod structures;
#[path = "less_slow_05_abstractions.rs"]
mod abstractions;
#[path = "less_slow_06_errors.rs"]
mod errors;
#[path = "less_slow_07_reflection.rs"]
mod reflection;
#[path = "less_slow_08_parallelism.rs"]
mod parallelism;
#[path = "less_slow_09_accelerators.rs"]
mod accelerators;
#[path = "less_slow_10_networking.rs"]
mod networking;

criterion_main!(
    basics::basics_benchmarks,
    numerics::sine_benchmarks,
    memory::memory_benchmarks,
    structures::structures_benchmarks,
    abstractions::pipelines_benchmarks,
    errors::logs_benchmarks,
    reflection::reflection_benchmarks,
    parallelism::parallelism_benchmarks,
    accelerators::accelerators_benchmarks,
    networking::networking_benchmarks,
);
