//! Parallelism — separate useful work, worker startup, dispatch, and sharing.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group};
use std::hint::black_box;
use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::sync_channel;
use std::thread;

const MAX_WORKERS: usize = 16;
const INCREMENTS: u64 = 20_000;

//? Each worker owns a slot and keeps borrowing the same task until its
//? inbox closes. Sending to every slot before waiting for results gives the
//? workers a chance to run together. Returning from the scope joins them.
pub(super) fn with_workers(
    workers: usize,
    task: impl Fn(usize) -> u64 + Sync,
    measure: impl FnOnce(&mut dyn FnMut() -> u64),
) {
    thread::scope(|scope| {
        let channels: Vec<_> = (0..workers)
            .map(|index| {
                let (start, inbox) = sync_channel(1);
                let (done, result) = sync_channel(1);
                let task = &task;
                scope.spawn(move || {
                    while inbox.recv().is_ok() {
                        if done.send(task(index)).is_err() {
                            break;
                        }
                    }
                });
                (start, result)
            })
            .collect();
        measure(&mut || {
            for (start, _) in &channels {
                start.send(()).unwrap();
            }
            channels
                .iter()
                .map(|(_, result)| result.recv().unwrap())
                .sum()
        });
    });
}

fn count_primes(limit: u64) -> u64 {
    (2..limit)
        .filter(|&candidate| {
            let mut divisor = 2;
            while divisor * divisor <= candidate {
                if candidate % divisor == 0 {
                    return false;
                }
                divisor += 1;
            }
            true
        })
        .count() as u64
}

#[repr(align(128))]
struct PackedCounters([AtomicU64; MAX_WORKERS]);

#[repr(align(128))]
struct PaddedCounter(AtomicU64);

fn bump(counter: &AtomicU64) -> u64 {
    for _ in 0..INCREMENTS {
        counter.fetch_add(1, Relaxed);
    }
    INCREMENTS
}

fn benchmark_parallelism(c: &mut Criterion) {
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8);
    let limits: Vec<_> = (0..workers)
        .map(|index| 40_000 + 512 * index as u64)
        .collect();

    //? Trial division keeps the payload small and the arithmetic substantial.
    //? Scoped threads borrow the inputs and pay startup per batch. With a
    //? warm pool the same tasks pay only dispatch and completion.
    let mut compute = c.benchmark_group("08_parallelism/compute");
    compute.bench_function("serial", |b| {
        b.iter(|| {
            black_box(&limits)
                .iter()
                .copied()
                .map(count_primes)
                .sum::<u64>()
        });
    });
    compute.bench_function("scoped_threads", |b| {
        b.iter(|| {
            thread::scope(|scope| {
                let handles: Vec<_> = black_box(&limits)
                    .iter()
                    .map(|limit| scope.spawn(move || count_primes(*limit)))
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| handle.join().unwrap())
                    .sum::<u64>()
            })
        });
    });
    compute.bench_function("warm_pool", |b| {
        let expected: u64 = limits.iter().copied().map(count_primes).sum();
        with_workers(
            workers,
            |index| count_primes(black_box(limits[index])),
            |dispatch| {
                assert_eq!(dispatch(), expected);
                b.iter(dispatch);
            },
        );
    });
    compute.finish();

    //? Empty tasks expose startup and dispatch without a kernel to hide the
    //? cost. Both rows wait for the full batch to complete.
    let mut startup = c.benchmark_group("08_parallelism/empty_tasks");
    startup.bench_function("spawn_join", |b| {
        b.iter(|| {
            let handles: Vec<_> = (0..workers)
                .map(|index| thread::spawn(move || black_box(index as u64)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .sum::<u64>()
        });
    });
    startup.bench_function("warm_dispatch", |b| {
        with_workers(
            workers,
            |index| black_box(index as u64),
            |dispatch| {
                black_box(dispatch());
                b.iter(dispatch);
            },
        );
    });
    startup.finish();

    //? Borrowing lets each worker read its chunk where it already lives. An
    //? owned copy moves the whole payload before the same reduction can begin.
    const CHUNK: usize = 1 << 19;
    let values: Vec<_> = (0..workers * CHUNK)
        .map(|index| (index % 251) as u64)
        .collect();
    let sum = |index: usize| {
        let first = index * CHUNK;
        black_box(&values[first..first + CHUNK]).iter().sum::<u64>()
    };
    let mut transfer = c.benchmark_group("08_parallelism/transfer");
    transfer.throughput(Throughput::Bytes((values.len() * size_of::<u64>()) as u64));
    transfer.bench_function("serial", |b| b.iter(|| (0..workers).map(sum).sum::<u64>()));
    transfer.bench_function("borrow", |b| {
        with_workers(workers, sum, |dispatch| {
            black_box(dispatch());
            b.iter(dispatch);
        });
    });
    transfer.bench_function("copy", |b| {
        with_workers(
            workers,
            |index| {
                let first = index * CHUNK;
                let owned = black_box(&values[first..first + CHUNK]).to_vec();
                black_box(owned.as_slice()).iter().sum::<u64>()
            },
            |dispatch| {
                black_box(dispatch());
                b.iter(dispatch);
            },
        );
    });
    transfer.finish();

    //? Relaxed atomics still require exclusive ownership of the cache line
    //? for each increment. Adjacent counters can contend even when workers
    //? touch different addresses. Padding each slot by alignment gives
    //? workers distinct lines on machines with lines of at most 128 bytes.
    //? Private accumulation gives up visibility until the final reduction.
    let mut contention = c.benchmark_group("08_parallelism/counters");
    for workers in [1, 2, 4, 8, MAX_WORKERS] {
        let shared = AtomicU64::new(0);
        let packed = PackedCounters(std::array::from_fn(|_| AtomicU64::new(0)));
        let padded: [PaddedCounter; MAX_WORKERS] =
            std::array::from_fn(|_| PaddedCounter(AtomicU64::new(0)));
        let total = workers as u64 * INCREMENTS;
        contention.throughput(Throughput::Elements(total));
        let counters: [(&str, [&AtomicU64; MAX_WORKERS]); 3] = [
            ("shared", [&shared; MAX_WORKERS]),
            ("adjacent", std::array::from_fn(|index| &packed.0[index])),
            ("padded", std::array::from_fn(|index| &padded[index].0)),
        ];
        for (name, slots) in counters {
            contention.bench_function(BenchmarkId::new(name, workers), |b| {
                with_workers(
                    workers,
                    |index| bump(slots[index]),
                    |dispatch| {
                        let sum_counters = || {
                            if name == "shared" {
                                shared.load(Relaxed)
                            } else {
                                slots[..workers].iter().map(|slot| slot.load(Relaxed)).sum()
                            }
                        };
                        let before = sum_counters();
                        dispatch();
                        assert_eq!(sum_counters() - before, total);
                        b.iter(dispatch);
                    },
                );
            });
        }
        contention.bench_function(BenchmarkId::new("private", workers), |b| {
            with_workers(
                workers,
                |_| (0..INCREMENTS).map(|_| black_box(1u64)).sum(),
                |dispatch| {
                    assert_eq!(dispatch(), total);
                    b.iter(dispatch);
                },
            );
        });
    }
    contention.finish();
}

criterion_group!(parallelism_benchmarks, benchmark_parallelism);
