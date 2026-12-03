//! Accelerators — scalar and explicit SIMD matrix multiplication on the CPU.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group};
use std::hint::black_box;
use std::ops::{AddAssign, Mul};

fn dot<T>(lhs: &[T], rhs: &[T]) -> T
where
    T: Copy + Default + AddAssign + Mul<Output = T>,
{
    let mut sum = T::default();
    for (&a, &b) in lhs.iter().zip(rhs) {
        sum += a * b;
    }
    sum
}

fn matmul<T>(
    lhs: &[T],
    rhs_transposed: &[T],
    output: &mut [T],
    side: usize,
    dot: impl Fn(&[T], &[T]) -> T,
) {
    for (row, result) in lhs.chunks_exact(side).zip(output.chunks_exact_mut(side)) {
        for (column, result) in rhs_transposed.chunks_exact(side).zip(result) {
            *result = dot(row, column);
        }
    }
}

//? Transpose the right operand before timing so both inputs to every dot
//? product are contiguous. SIMD accumulates several partial sums and reduces
//? them at the end. The scalar tail handles dimensions beyond a full vector.
//? Changing the addition order can also change floating-point rounding.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn dot_simd(lhs: &[f32], rhs: &[f32]) -> f32 {
    use std::arch::x86_64::*;

    let left = lhs.chunks_exact(8);
    let right = rhs.chunks_exact(8);
    let tail = dot(left.remainder(), right.remainder());
    let mut sum = _mm256_setzero_ps();
    for (a, b) in left.zip(right) {
        // Each chunk has eight lanes, and loadu accepts an unaligned address.
        let (a, b) = unsafe { (_mm256_loadu_ps(a.as_ptr()), _mm256_loadu_ps(b.as_ptr())) };
        sum = _mm256_add_ps(sum, _mm256_mul_ps(a, b));
    }
    let mut lanes = [0.0f32; 8];
    unsafe { _mm256_storeu_ps(lanes.as_mut_ptr(), sum) };
    lanes.into_iter().sum::<f32>() + tail
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn dot_simd(lhs: &[f32], rhs: &[f32]) -> f32 {
    use std::arch::aarch64::*;

    let left = lhs.chunks_exact(4);
    let right = rhs.chunks_exact(4);
    let tail = dot(left.remainder(), right.remainder());
    let mut sum = vdupq_n_f32(0.0);
    for (a, b) in left.zip(right) {
        // Each pointer spans four f32 lanes.
        let (a, b) = unsafe { (vld1q_f32(a.as_ptr()), vld1q_f32(b.as_ptr())) };
        sum = vaddq_f32(sum, vmulq_f32(a, b));
    }
    vaddvq_f32(sum) + tail
}

fn benchmark_accelerators(c: &mut Criterion) {
    #[cfg(target_arch = "x86_64")]
    let simd = std::arch::is_x86_feature_detected!("avx").then_some("avx_f32");
    #[cfg(target_arch = "aarch64")]
    let simd = std::arch::is_aarch64_feature_detected!("neon").then_some("neon_f32");

    //? Compare two precisions and several problem sizes with preallocated
    //? output. Throughput counts a multiply and an add per inner iteration.
    //? This chapter measures CPU lanes using std::arch. GPU kernels and
    //? transfers require a device runtime and their own measurements.
    let mut group = c.benchmark_group("09_accelerators/cpu_matmul");
    for side in [17, 64, 128] {
        let lhs: Vec<_> = (0..side * side)
            .map(|i| ((i * 13 + i / side) % 29) as f32 - 14.0)
            .collect();
        let rhs: Vec<_> = (0..side * side)
            .map(|i| ((i * 7 + i / side) % 19) as f32 - 9.0)
            .collect();
        let rhs_t: Vec<_> = (0..side * side)
            .map(|i| rhs[i % side * side + i / side])
            .collect();
        let lhs_f64: Vec<_> = lhs.iter().copied().map(f64::from).collect();
        let rhs_f64: Vec<_> = rhs_t.iter().copied().map(f64::from).collect();
        let mut output = vec![0.0; side * side];
        let mut output_f64 = vec![0.0; side * side];
        group.throughput(Throughput::Elements(2 * (side as u64).pow(3)));
        group.bench_function(BenchmarkId::new("scalar_f32", side), |b| {
            b.iter(|| {
                matmul(black_box(&lhs), black_box(&rhs_t), &mut output, side, dot);
                black_box(output.as_slice());
            });
        });
        group.bench_function(BenchmarkId::new("scalar_f64", side), |b| {
            b.iter(|| {
                matmul(
                    black_box(&lhs_f64),
                    black_box(&rhs_f64),
                    &mut output_f64,
                    side,
                    dot,
                );
                black_box(output_f64.as_slice());
            });
        });

        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if let Some(name) = simd {
            // Feature detection above makes this call valid on the current CPU.
            let vector_dot = |a: &[f32], b: &[f32]| unsafe { dot_simd(a, b) };
            let mut expected = vec![0.0; side * side];
            matmul(&lhs, &rhs_t, &mut expected, side, dot);
            matmul(&lhs, &rhs_t, &mut output, side, vector_dot);
            // These small integer-valued inputs have exact products and sums in f32.
            assert_eq!(output, expected);
            group.bench_function(BenchmarkId::new(name, side), |b| {
                b.iter(|| {
                    matmul(
                        black_box(&lhs),
                        black_box(&rhs_t),
                        &mut output,
                        side,
                        vector_dot,
                    );
                    black_box(output.as_slice());
                });
            });
        }
    }
    group.finish();
}

criterion_group!(accelerators_benchmarks, benchmark_accelerators);
