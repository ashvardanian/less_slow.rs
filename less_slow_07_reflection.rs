//! Reflection — static field access, explicit metadata, and runtime types.

use criterion::{Criterion, criterion_group};
use std::any::Any;
use std::hint::black_box;

struct Sample {
    value: u64,
    count: u64,
}

trait Field<const INDEX: usize> {
    fn read(&self) -> u64;
}

type Getter = fn(&Sample) -> u64;

//? A macro can generate the trait implementations and the table from one
//? field list. Const generics let the compiler resolve a known index, while
//? the table resolves names supplied by configuration or a protocol.
macro_rules! fields {
    ($($index:literal => $field:ident),+ $(,)?) => {
        $(
            impl Field<$index> for Sample {
                fn read(&self) -> u64 {
                    self.$field
                }
            }
        )+
        const FIELDS: &[(&str, Getter)] = &[$((stringify!($field), |row| row.$field)),+];
    };
}
fields!(0 => value, 1 => count);

fn lookup(name: &str) -> Option<Getter> {
    FIELDS
        .iter()
        .find(|(field, _)| *field == name)
        .map(|entry| entry.1)
}

fn benchmark_reflection(c: &mut Criterion) {
    let sample = Sample { value: 7, count: 3 };
    let getter = lookup(black_box("value")).unwrap();
    let mut fields = c.benchmark_group("07_reflection/field_access");
    fields.bench_function("direct", |b| b.iter(|| black_box(&sample).value));
    fields.bench_function("const_generic", |b| {
        b.iter(|| <Sample as Field<0>>::read(black_box(&sample)));
    });
    fields.bench_function("lookup_by_name", |b| {
        b.iter(|| lookup(black_box("value")).unwrap()(black_box(&sample)));
    });
    fields.bench_function("cached_getter", |b| {
        b.iter(|| getter(black_box(&sample)));
    });
    fields.finish();

    //? Any retains the identity of a concrete 'static type across an erased
    //? boundary. downcast_ref checks that identity and recovers a borrowed
    //? reference. Field names and callable signatures need explicit metadata.
    let erased: &dyn Any = &sample;
    let downcast = black_box(erased).downcast_ref::<Sample>().unwrap();
    let mut introspection = c.benchmark_group("07_reflection/introspection");
    introspection.bench_function("downcast_each_read", |b| {
        b.iter(|| black_box(erased).downcast_ref::<Sample>().unwrap().value);
    });
    introspection.bench_function("downcast_once", |b| {
        b.iter(|| black_box(downcast).value);
    });
    introspection.finish();
}

criterion_group!(reflection_benchmarks, benchmark_reflection);
