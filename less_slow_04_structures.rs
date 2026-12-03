//! Structures — field order, columns, and parsing borrowed text.

use criterion::{Criterion, Throughput, criterion_group};
use std::collections::{BTreeMap, HashMap};
use std::hint::black_box;
use std::mem::size_of;

//? repr(C) fixes the field order, including any padding the order requires.
//? Putting equally aligned fields together typically leaves less padding.
//? Rust's default representation gives the compiler freedom to reorder fields.
#[repr(C)]
struct Row {
    active: bool,
    value: u64,
    kind: u8,
    timestamp: u64,
}

#[repr(C)]
struct CompactRow {
    value: u64,
    timestamp: u64,
    active: bool,
    kind: u8,
}

fn benchmark_structures(c: &mut Criterion) {
    const ROWS: usize = 65_536;
    let rows: Vec<_> = (0..ROWS)
        .map(|index| Row {
            active: index % 3 != 0,
            value: index as u64 ^ 42,
            kind: (index % 8) as u8,
            timestamp: index as u64,
        })
        .collect();
    let compact: Vec<_> = rows
        .iter()
        .map(|row| CompactRow {
            value: row.value,
            timestamp: row.timestamp,
            active: row.active,
            kind: row.kind,
        })
        .collect();
    let active: Vec<_> = rows.iter().map(|row| row.active).collect();
    let values: Vec<_> = rows.iter().map(|row| row.value).collect();

    //? All three queries sum the value of active rows. A column scan can
    //? leave the kind and timestamp columns untouched. The benchmark names
    //? report the inline size of each row on the current target.
    let mut layout = c.benchmark_group("04_structures/filter_sum");
    layout.throughput(Throughput::Elements(ROWS as u64));
    layout.bench_function(format!("rows_{}B", size_of::<Row>()), |b| {
        b.iter(|| {
            black_box(&rows)
                .iter()
                .filter(|row| row.active)
                .map(|row| row.value)
                .sum::<u64>()
        });
    });
    layout.bench_function(format!("compact_rows_{}B", size_of::<CompactRow>()), |b| {
        b.iter(|| {
            black_box(&compact)
                .iter()
                .filter(|row| row.active)
                .map(|row| row.value)
                .sum::<u64>()
        });
    });
    layout.bench_function("columns", |b| {
        b.iter(|| {
            black_box(&active)
                .iter()
                .zip(black_box(&values))
                .filter(|&(&active, _)| active)
                .map(|(_, &value)| value)
                .sum::<u64>()
        });
    });
    layout.finish();

    //? split and split_once return views into the original UTF-8 storage.
    //? Both extract the first field and parse the second from simple,
    //? unquoted CSV records. The third field is irrelevant to this query.
    let text: String = (0..1024)
        .map(|index| format!("row,{index},active\n"))
        .collect();
    let mut parsing = c.benchmark_group("04_structures/parse");
    parsing.throughput(Throughput::Bytes(text.len() as u64));
    parsing.bench_function("split", |b| {
        b.iter(|| {
            black_box(text.as_str())
                .lines()
                .map(|line| line.split(',').nth(1).unwrap().parse::<u64>().unwrap())
                .sum::<u64>()
        });
    });
    parsing.bench_function("split_once", |b| {
        b.iter(|| {
            black_box(text.as_str())
                .lines()
                .map(|line| {
                    let (_, rest) = line.split_once(',').unwrap();
                    let (field, _) = rest.split_once(',').unwrap();
                    field.parse::<u64>().unwrap()
                })
                .sum::<u64>()
        });
    });
    parsing.finish();

    //? HashMap hashes the borrowed key. BTreeMap compares keys along a tree
    //? and also keeps them sorted. Neither lookup needs to create a String.
    let keys: Vec<_> = (0..4096).map(|index| format!("field_{index:04}")).collect();
    let entries = keys.iter().map(String::as_str).zip(0usize..);
    let hashed: HashMap<_, _> = entries.clone().collect();
    let sorted: BTreeMap<_, _> = entries.collect();
    let queries: Vec<_> = keys.iter().step_by(13).map(String::as_str).collect();
    let mut lookup = c.benchmark_group("04_structures/lookup");
    lookup.throughput(Throughput::Elements(queries.len() as u64));
    lookup.bench_function("hash_map", |b| {
        b.iter(|| {
            black_box(&queries)
                .iter()
                .map(|&key| hashed[key])
                .sum::<usize>()
        });
    });
    lookup.bench_function("btree_map", |b| {
        b.iter(|| {
            black_box(&queries)
                .iter()
                .map(|&key| sorted[key])
                .sum::<usize>()
        });
    });
    lookup.finish();
}

criterion_group!(structures_benchmarks, benchmark_structures);
