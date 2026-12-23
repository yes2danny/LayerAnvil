//! Orbit v1's seed is a file-format contract. Use the same one-word
//! init_by_array, MT19937, and rejection sampling as random.Random(seed).
//! Re-shuffle the previous candidate order on *every* generation attempt.

const N: usize = 624;

pub(super) struct Shuffle {
    state: [u32; N],
    cursor: usize,
}

impl Shuffle {
    pub(super) fn new(seed: u32) -> Self {
        let mut state = [0u32; N];
        state[0] = 19_650_218;
        let mix = |x: u32, factor: u32| (x ^ (x >> 30)).wrapping_mul(factor);
        for i in 1..N {
            state[i] = mix(state[i - 1], 1_812_433_253).wrapping_add(i as u32);
        }
        let mut i = 1;
        for (rounds, factor) in [(N, 1_664_525), (N - 1, 1_566_083_941)] {
            for _ in 0..rounds {
                let x = state[i] ^ mix(state[i - 1], factor);
                state[i] = if rounds == N {
                    x.wrapping_add(seed)
                } else {
                    x.wrapping_sub(i as u32)
                };
                i += 1;
                if i == N {
                    state[0] = state[N - 1];
                    i = 1;
                }
            }
        }
        state[0] = 0x8000_0000;
        Self { state, cursor: N }
    }

    fn next(&mut self) -> u32 {
        if self.cursor == N {
            for i in 0..N {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % N] & 0x7fff_ffff);
                self.state[i] =
                    self.state[(i + 397) % N] ^ (y >> 1) ^ if y & 1 == 1 { 0x9908_b0df } else { 0 };
            }
            self.cursor = 0;
        }
        let mut y = self.state[self.cursor];
        self.cursor += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    pub(super) fn apply<T>(&mut self, candidates: &mut [T]) {
        for i in (1..candidates.len()).rev() {
            let bits_to_skip = ((i + 1) as u32).leading_zeros();
            loop {
                let j = (self.next() >> bits_to_skip) as usize;
                if j <= i {
                    candidates.swap(i, j);
                    break;
                }
            }
        }
    }
}

#[test]
fn v1_seed() {
    assert_eq!(Shuffle::new(847291).next(), 2_338_983_260);
}
