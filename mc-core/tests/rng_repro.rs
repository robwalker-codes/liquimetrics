use mc_core::{rng::StreamId, RngFactory, Seed};
use rand::RngCore;

#[test]
fn rng_reproducible_by_seed() {
    let factory = RngFactory::chacha(Seed::new(999));
    let mut first = factory.stream(StreamId(12));
    let mut second = factory.stream(StreamId(12));
    let seq_a: Vec<u64> = (0..5).map(|_| first.next_u64()).collect();
    let seq_b: Vec<u64> = (0..5).map(|_| second.next_u64()).collect();
    assert_eq!(seq_a, seq_b);
}
