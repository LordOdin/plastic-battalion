const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876,
    963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086,
    29794, 32767,
];

#[derive(Clone, Copy, Default)]
pub struct Reel {
    value: i32,
    index: i32,
}

impl Reel {
    pub fn read(&mut self, code: u8) -> f32 {
        let step = STEPS[self.index as usize];
        let part = (step >> 3) + [4, 2, 1].iter().zip([0, 1, 2]).filter(|(bit, _)| code & **bit as u8 != 0).map(|(_, by)| step >> by).sum::<i32>();
        self.value = (self.value + if code & 8 != 0 { -part } else { part }).clamp(-32768, 32767);
        self.index = (self.index + [-1, -1, -1, -1, 2, 4, 6, 8][(code & 7) as usize]).clamp(0, 88);
        self.value as f32 / 32768.0
    }

    pub fn write(&mut self, x: f32) -> u8 {
        let miss = |code: &u8| (Reel::read(&mut self.clone(), *code) - x).abs();
        let code = (0..16u8).min_by(|a, b| miss(a).total_cmp(&miss(b))).unwrap_or(0);
        self.read(code);
        code
    }
}

pub fn pack(left: &[f32], right: &[f32]) -> Vec<u8> {
    let mut reels = [Reel::default(); 2];
    left.iter().zip(right).map(|(l, r)| reels[0].write(*l) | reels[1].write(*r) << 4).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tape_sounds_like_what_went_in() {
        let wave = |pitch: f32| (0..48000).map(|i| (i as f32 * pitch).sin() * 0.6).collect::<Vec<_>>();
        let (left, right) = (wave(0.03), wave(0.11));
        let mut reels = [Reel::default(); 2];
        let mut off = [0.0f32; 2];
        for (n, byte) in pack(&left, &right).into_iter().enumerate() {
            for (side, want) in [left[n], right[n]].into_iter().enumerate() {
                off[side] += (reels[side].read(byte >> (side * 4) & 15) - want).powi(2);
            }
        }
        assert!(off.iter().all(|o| (o / 48000.0).sqrt() < 0.01), "{off:?}");
    }
}
