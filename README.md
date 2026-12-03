# _Less Slow_ Rust

> The spiritual little brother of [`less_slow.cpp`](https://github.com/ashvardanian/less_slow.cpp).
> For scripting, tool integration, and data processing, see [`less_slow.py`](https://github.com/ashvardanian/less_slow.py).
> The benchmarks in this repository don't aim to cover every topic entirely, but they help form a mindset and intuition for performance-oriented software design.

Bugs, security vulnerabilities, and performance bottlenecks are common in modern code.
University curricula often teach outdated concepts, while bootcamps oversimplify crucial software development principles.

![Less Slow Rust](https://github.com/ashvardanian/ashvardanian/blob/master/repositories/less_slow.rs.jpg?raw=true)

This repository offers practical examples of writing efficient Rust code.
The benchmarks range from branches, memory layout, and pipeline abstractions to parallel execution, CPU SIMD, and loopback networking.
Some of the highlights include:

- Experimental coroutines can be 3x faster than [`async-stream`](https://crates.io/crates/async-stream).
- Discouraged ["internal" math intrinsics](https://doc.rust-lang.org/std/intrinsics/) can yield a 5x speedup.

## Chapter Map

The numbered chapters are ordered from the silicon outward and share their numbering with the C++ and Python editions.

| Chapter                                          | Topics                                                                  |
| ------------------------------------------------ | ----------------------------------------------------------------------- |
| [01. Basics](less_slow_01_basics.rs)             | Branch prediction, function calls, random inputs, and string assembly   |
| [02. Numerics](less_slow_02_numerics.rs)         | Sine approximations and relaxed floating-point operations               |
| [03. Memory](less_slow_03_memory.rs)             | Buffer reuse, borrowed slices, and reference counting                   |
| [04. Structures](less_slow_04_structures.rs)     | Struct layout, column scans, text parsing, and associative containers   |
| [05. Abstractions](less_slow_05_abstractions.rs) | Closures, iterators, dynamic dispatch, coroutines, and streams          |
| [06. Errors](less_slow_06_errors.rs)             | Log formatting and buffer reuse                                         |
| [07. Reflection](less_slow_07_reflection.rs)     | Const generics, trait and macro metadata, field lookup, and `Any`       |
| [08. Parallelism](less_slow_08_parallelism.rs)   | Scoped threads, worker pools, buffer sharing, and atomic contention     |
| [09. Accelerators](less_slow_09_accelerators.rs) | Scalar and CPU SIMD matrix multiplication with `std::arch`              |
| [10. Networking](less_slow_10_networking.rs)     | Loopback TCP, UDP, HTTP framing, pipelining, and concurrent connections |

The chapters register their benchmarks with Criterion and share the [benchmark runner](less_slow.rs).

## Run Benchmarks

The benchmark target requires Rust 1.100 or newer on the nightly channel for coroutines and floating-point intrinsics.

```sh
git clone https://github.com/ashvardanian/less_slow.rs.git
cd less_slow.rs
cargo bench                      # Run all benchmarks
cargo bench -- maclaurin         # Filter benchmarks by name
```
