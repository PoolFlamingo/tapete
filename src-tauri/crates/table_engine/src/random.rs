//! **Deterministic randomness**: xoshiro256** seeded with SplitMix64.
//!
//! Our own and not the `rand` crate: it is a few lines with published test vectors, and
//! what matters is that it gives the same result on every machine and in every version.
//! The entropy is provided by the app (the seed); the result of each roll travels inside
//! the event, so no one else needs the generator's state.

/// SplitMix64: to seed xoshiro from a single `u64`.
#[derive(Debug, Clone)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// xoshiro256**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut sm = SplitMix64::new(seed);
        let s = [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()];
        Rng { s }
    }

    /// From the state as is (for the test vectors).
    pub fn from_state(s: [u64; 4]) -> Self {
        Rng { s }
    }

    pub fn next_u64(&mut self) -> u64 {
        let outcome = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        outcome
    }

    /// A number in `0..n` without bias (by rejection). `n == 0` gives 0.
    pub fn below(&mut self, n: u64) -> u64 {
        if n <= 1 {
            return 0;
        }
        // The largest multiple of n that fits: what is above it is discarded.
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let x = self.next_u64();
            if x < zone {
                return x % n;
            }
        }
    }

    /// A number in `1..=faces`.
    pub fn below_or_equal(&mut self, faces: u32) -> u32 {
        // `below(faces)` is less than `faces`, which fits in u32.
        (self.below(u64::from(faces)) as u32) + 1
    }

    pub fn coin(&mut self) -> bool {
        self.next_u64() >> 63 == 1
    }

    /// Fisher–Yates.
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            v.swap(i, j);
        }
    }

    /// `n` distinct positions in `0..total`, in the order they came out.
    pub fn choose(&mut self, total: usize, n: usize) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..total).collect();
        self.shuffle(&mut idx);
        idx.truncate(n.min(total));
        idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SplitMix64 reference vector (seed 1234567, from Vigna's implementation).
    #[test]
    fn splitmix64_reference_vector() {
        let mut s = SplitMix64::new(1_234_567);
        let expected = [
            6_457_827_717_110_365_317u64,
            3_203_168_211_198_807_973,
            9_817_491_932_198_370_423,
            4_593_380_528_125_082_431,
            16_408_922_859_458_223_821,
        ];
        for e in expected {
            assert_eq!(s.next_u64(), e);
        }
    }

    /// xoshiro256** reference vector (state 1, 2, 3, 4).
    #[test]
    fn xoshiro_reference_vector() {
        let mut a = Rng::from_state([1, 2, 3, 4]);
        let expected = [
            11_520u64,
            0,
            1_509_978_240,
            1_215_971_899_390_074_240,
            1_216_172_134_540_287_360,
            607_988_272_756_665_600,
            16_172_922_978_634_559_625,
            8_476_171_486_693_032_832,
            10_595_114_339_597_558_777,
            2_904_607_092_377_533_576,
        ];
        for e in expected {
            assert_eq!(a.next_u64(), e);
        }
    }

    #[test]
    fn d20_unbiased() {
        let mut a = Rng::new(42);
        let mut count = [0u32; 20];
        let n = 100_000;
        for _ in 0..n {
            let x = a.below_or_equal(20);
            assert!((1..=20).contains(&x));
            count[(x - 1) as usize] += 1;
        }
        for c in count {
            let f = f64::from(c) / f64::from(n);
            assert!((0.047..=0.053).contains(&f), "frequency {f}");
        }
    }

    #[test]
    fn shuffle_is_deterministic() {
        let mut v1: Vec<u32> = (0..100).collect();
        let mut v2 = v1.clone();
        Rng::new(7).shuffle(&mut v1);
        Rng::new(7).shuffle(&mut v2);
        assert_eq!(v1, v2);
        assert_ne!(v1, (0..100).collect::<Vec<_>>());
        let mut v3: Vec<u32> = (0..100).collect();
        Rng::new(8).shuffle(&mut v3);
        assert_ne!(v1, v3);
    }
}
