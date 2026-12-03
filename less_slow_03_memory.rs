//! Memory — allocation, borrowing, and reference-counted ownership.

use criterion::{Criterion, Throughput, criterion_group};
use std::hint::black_box;
use std::rc::Rc;
use std::sync::Arc;

fn benchmark_memory(c: &mut Criterion) {
    const BYTES: usize = 64 * 1024;
    let payload: Vec<_> = (0..BYTES).map(|index| index as u8).collect();
    let mut buffer = Vec::with_capacity(BYTES);

    //? Both paths write the same bytes. Clearing a Vec keeps its allocation,
    //? so a long-lived buffer can serve one message after another.
    let mut buffers = c.benchmark_group("03_memory/buffers");
    buffers.throughput(Throughput::Bytes(BYTES as u64));
    buffers.bench_function("allocate", |b| {
        b.iter(|| {
            let fresh = black_box(payload.as_slice()).to_vec();
            black_box(fresh.as_slice());
        });
    });
    buffers.bench_function("reuse", |b| {
        b.iter(|| {
            buffer.clear();
            buffer.extend_from_slice(black_box(&payload));
            black_box(buffer.as_slice());
        });
    });
    buffers.finish();

    //? A borrowed window carries a pointer and a length. A copied window
    //? owns its bytes independently, at a cost that grows with its length.
    let mut slices = c.benchmark_group("03_memory/slices");
    slices.bench_function("borrow", |b| {
        b.iter(|| &black_box(&payload)[128..BYTES - 128]);
    });
    slices.bench_function("copy", |b| {
        b.iter(|| {
            let owned = black_box(&payload)[128..BYTES - 128].to_vec();
            black_box(owned.as_slice());
        });
    });
    slices.finish();

    //? Rc and Arc both share one allocation. Arc updates the reference count
    //? atomically so ownership can cross threads. Keep the original alive to
    //? measure a clone and drop without timing the final deallocation.
    let rc = Rc::<[u8]>::from(payload.as_slice());
    let arc = Arc::<[u8]>::from(payload.as_slice());
    let mut ownership = c.benchmark_group("03_memory/ownership");
    ownership.bench_function("borrow", |b| b.iter(|| black_box(&payload).as_slice()));
    ownership.bench_function("rc_clone_drop", |b| {
        b.iter(|| drop(black_box(Rc::clone(black_box(&rc)))));
    });
    ownership.bench_function("arc_clone_drop", |b| {
        b.iter(|| drop(black_box(Arc::clone(black_box(&arc)))));
    });
    ownership.finish();
}

criterion_group!(memory_benchmarks, benchmark_memory);
