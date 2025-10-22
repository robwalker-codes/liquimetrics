use criterion::{criterion_group, criterion_main, Criterion};
use mc_core::{sobol::SobolSampler, Seed, StreamId};

fn bench_sobol(c: &mut Criterion) {
    c.bench_function("sobol_3d", |b| {
        b.iter(|| {
            let mut sampler = SobolSampler::with_seed(3, Seed::new(7), StreamId(0)).unwrap();
            let mut acc = 0.0;
            for _ in 0..1024 {
                let vec = sampler.next_vector();
                acc += vec[0];
            }
            acc
        })
    });
}

criterion_group!(benches, bench_sobol);
criterion_main!(benches);
