//! Logical replay profile. No wall clock, threads, or security randomness.
use std::collections::BTreeMap;
#[derive(Default)]
pub struct Clock<E> {
    now: u64,
    ready: BTreeMap<(u64, u64, u64), E>,
}
impl<E> Clock<E> {
    pub fn schedule(&mut self, time: u64, actor: u64, sequence: u64, event: E) -> Result<(), E> {
        let key = (time, actor, sequence);
        if time < self.now || self.ready.contains_key(&key) {
            return Err(event);
        }
        self.ready.insert(key, event);
        Ok(())
    }
    pub fn pop(&mut self) -> Option<(u64, u64, E)> {
        let ((time, actor, _), event) = self.ready.pop_first()?;
        self.now = time;
        Some((time, actor, event))
    }
}
// Indexed SplitMix64 finalizer with explicit wrapping. Scientific fixture only.
pub fn sample_v1(seed: u64, stream: u32, index: u32) -> u64 {
    let mut z = seed
        .wrapping_add(((stream as u64) << 32) | index as u64)
        .wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
#[test]
fn reproducible() {
    assert_eq!(sample_v1(0, 0, 0), 0xe220a8397b1dcdaf);
    let run = |order: [u32; 4]| {
        let mut c = Clock::default();
        for i in order {
            c.schedule(10, (i % 2) as u64, i as u64, sample_v1(42, i % 2, i))
                .unwrap()
        }
        assert!(c.schedule(10, 0, 0, 0).is_err());
        let mut out = vec![];
        while let Some(e) = c.pop() {
            out.push(e)
        }
        assert!(c.schedule(9, 0, 0, 0).is_err());
        out
    };
    let a = run([0, 1, 2, 3]);
    assert_eq!(a, run([2, 1, 3, 0]));
    assert_eq!(a[1].1, 0);
    assert_eq!(a[2].1, 1);
}
