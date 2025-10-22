use mc_core::{sobol::SobolSampler, Seed, StreamId};
use proptest::prelude::*;

proptest! {
    #[test]
    fn sobol_repro(seed in 0u64..1000, stream in 0u64..100) {
        let mut sampler_a = SobolSampler::with_seed(3, Seed::new(seed), StreamId(stream)).unwrap();
        let mut sampler_b = SobolSampler::with_seed(3, Seed::new(seed), StreamId(stream)).unwrap();
        for _ in 0..8 {
            prop_assert_eq!(sampler_a.next(), sampler_b.next());
        }
    }
}
