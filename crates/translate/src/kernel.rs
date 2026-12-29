use std::sync::OnceLock;

const LANES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "aarch64")]
    Neon,
    Portable,
}

impl Kernel {
    pub fn best() -> Self {
        static BEST: OnceLock<Kernel> = OnceLock::new();
        *BEST.get_or_init(Self::detect)
    }

    #[cfg(target_arch = "x86_64")]
    fn detect() -> Self {
        match is_x86_feature_detected!("avx2") {
            true => Self::Avx2,
            false => Self::Portable,
        }
    }

    #[cfg(target_arch = "aarch64")]
    fn detect() -> Self {
        match std::arch::is_aarch64_feature_detected!("neon") {
            true => Self::Neon,
            false => Self::Portable,
        }
    }

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn detect() -> Self {
        Self::Portable
    }

    pub fn dot4(self, input: &[i8], rows: [&[i8]; 4]) -> [i32; 4] {
        assert!(rows.iter().all(|row| row.len() == input.len()));
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::dot4(input, rows) },
            #[cfg(target_arch = "aarch64")]
            Self::Neon => unsafe { arm::dot4(input, rows) },
            Self::Portable => rows.map(|row| dot_tail(input, row)),
        }
    }

    pub fn quantize(self, input: &[f32], scale: f32, out: &mut [i8]) {
        assert_eq!(input.len(), out.len());
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::quantize(input, scale, out) },
            _ => quantize(input, scale, out),
        }
    }

    pub fn dot(self, left: &[f32], right: &[f32]) -> f32 {
        assert_eq!(left.len(), right.len());
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::dot(left, right) },
            _ => dot(left, right),
        }
    }

    pub fn add_scaled(self, out: &mut [f32], input: &[f32], scale: f32) {
        assert_eq!(out.len(), input.len());
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::add_scaled(out, input, scale) },
            _ => add_scaled(out, input, scale),
        }
    }

    pub fn softmax(self, values: &mut [f32]) {
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::softmax(values) },
            _ => softmax(values),
        }
    }

    pub fn likeliest(self, scores: &[f32], count: usize) -> Vec<(usize, f32)> {
        let total = match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::total(scores) },
            _ => total(scores),
        };
        let mut best: Vec<(usize, f32)> = Vec::with_capacity(count + 1);
        for (at, &score) in scores.iter().enumerate() {
            if best.len() == count && best.last().is_some_and(|last| score <= last.1) {
                continue;
            }
            let place = best.partition_point(|other| other.1 >= score);
            best.insert(place, (at, score));
            best.truncate(count);
        }
        best.retain(|(_, score)| score.is_finite());
        best.into_iter()
            .map(|(at, score)| (at, score - total))
            .collect()
    }

    pub fn sigmoid(self, values: &mut [f32]) {
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::sigmoid(values) },
            _ => sigmoid(values),
        }
    }

    pub fn normalize(self, values: &mut [f32], scale: &[f32], bias: &[f32]) {
        assert!(values.len() == scale.len() && values.len() == bias.len());
        match self {
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => unsafe { x86::normalize(values, scale, bias) },
            _ => normalize(values, scale, bias),
        }
    }
}

fn dot_tail(input: &[i8], row: &[i8]) -> i32 {
    input
        .iter()
        .zip(row)
        .map(|(&a, &b)| i32::from(i16::from(a) * i16::from(b)))
        .sum()
}

#[inline(always)]
fn quantize(input: &[f32], scale: f32, out: &mut [i8]) {
    for (out, &value) in out.iter_mut().zip(input) {
        *out = (value * scale).round_ties_even().clamp(-127.0, 127.0) as i8;
    }
}

#[inline(always)]
fn sum(lanes: [f32; LANES]) -> f32 {
    let [a, b, c, d, e, f, g, h] = lanes;
    ((a + e) + (b + f)) + ((c + g) + (d + h))
}

#[inline(always)]
fn dot(left: &[f32], right: &[f32]) -> f32 {
    let mut lanes = [0.0; LANES];
    let (left, left_tail) = left.as_chunks::<LANES>();
    let (right, right_tail) = right.as_chunks::<LANES>();
    for (left, right) in left.iter().zip(right) {
        for lane in 0..LANES {
            lanes[lane] += left[lane] * right[lane];
        }
    }
    let tail: f32 = left_tail.iter().zip(right_tail).map(|(a, b)| a * b).sum();
    sum(lanes) + tail
}

#[inline(always)]
fn add_scaled(out: &mut [f32], input: &[f32], scale: f32) {
    for (out, &value) in out.iter_mut().zip(input) {
        *out += value * scale;
    }
}

#[inline(always)]
fn exp(value: f32) -> f32 {
    let scaled = value.clamp(-87.0, 87.0) * std::f32::consts::LOG2_E;
    let whole = scaled.round_ties_even();
    let rest = (scaled - whole) * std::f32::consts::LN_2;
    let curve = 1.0
        + rest
            * (1.0
                + rest
                    * (0.5
                        + rest
                            * (1.0 / 6.0
                                + rest * (1.0 / 24.0 + rest * (1.0 / 120.0 + rest / 720.0)))));
    let power = f32::from_bits((((whole as i32) + 127) << 23) as u32);
    curve * power
}

#[inline(always)]
fn softmax(values: &mut [f32]) {
    let top = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for value in values.iter_mut() {
        *value = exp(*value - top);
    }
    let (chunks, tail) = values.as_chunks::<LANES>();
    let mut lanes = [0.0; LANES];
    for chunk in chunks {
        for lane in 0..LANES {
            lanes[lane] += chunk[lane];
        }
    }
    let total = sum(lanes) + tail.iter().sum::<f32>();
    for value in values {
        *value /= total;
    }
}

#[inline(always)]
fn total(values: &[f32]) -> f32 {
    let (chunks, tail) = values.as_chunks::<LANES>();
    let mut tops = [f32::NEG_INFINITY; LANES];
    for chunk in chunks {
        for lane in 0..LANES {
            tops[lane] = if chunk[lane] > tops[lane] {
                chunk[lane]
            } else {
                tops[lane]
            };
        }
    }
    let top = tops
        .iter()
        .chain(tail)
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let mut lanes = [0.0; LANES];
    for chunk in chunks {
        for lane in 0..LANES {
            lanes[lane] += exp(chunk[lane] - top);
        }
    }
    top + (sum(lanes) + tail.iter().map(|&value| exp(value - top)).sum::<f32>()).ln()
}

#[inline(always)]
fn sigmoid(values: &mut [f32]) {
    for value in values {
        *value = 1.0 / (1.0 + exp(-*value));
    }
}

#[inline(always)]
fn normalize(values: &mut [f32], scale: &[f32], bias: &[f32]) {
    let count = values.len() as f32;
    let mut lanes = [0.0; LANES];
    let (chunks, tail) = values.as_chunks::<LANES>();
    for chunk in chunks {
        for lane in 0..LANES {
            lanes[lane] += chunk[lane];
        }
    }
    let mean = (sum(lanes) + tail.iter().sum::<f32>()) / count;
    for value in values.iter_mut() {
        *value -= mean;
    }
    let spread = (dot(values, values) / count + 1e-9).sqrt();
    for ((value, &scale), &bias) in values.iter_mut().zip(scale).zip(bias) {
        *value = scale * (*value / spread) + bias;
    }
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx2")]
    pub fn dot4(input: &[i8], rows: [&[i8]; 4]) -> [i32; 4] {
        let ones = _mm256_set1_epi16(1);
        let mut sums = [_mm256_setzero_si256(); 4];
        let whole = input.len() / 32 * 32;
        for at in (0..whole).step_by(32) {
            let left = unsafe { _mm256_loadu_si256(input.as_ptr().add(at).cast()) };
            let size = _mm256_abs_epi8(left);
            for (sum, row) in sums.iter_mut().zip(rows) {
                debug_assert!(at + 32 <= row.len());
                let right = unsafe { _mm256_loadu_si256(row.as_ptr().add(at).cast()) };
                let pairs = _mm256_maddubs_epi16(size, _mm256_sign_epi8(right, left));
                *sum = _mm256_add_epi32(*sum, _mm256_madd_epi16(pairs, ones));
            }
        }
        let halves = _mm256_hadd_epi32(
            _mm256_hadd_epi32(sums[0], sums[1]),
            _mm256_hadd_epi32(sums[2], sums[3]),
        );
        let total = _mm_add_epi32(
            _mm256_castsi256_si128(halves),
            _mm256_extracti128_si256::<1>(halves),
        );
        let mut out = [0; 4];
        unsafe { _mm_storeu_si128(out.as_mut_ptr().cast(), total) };
        for (out, row) in out.iter_mut().zip(rows) {
            *out += super::dot_tail(&input[whole..], &row[whole..]);
        }
        out
    }

    #[target_feature(enable = "avx2")]
    pub fn quantize(input: &[f32], scale: f32, out: &mut [i8]) {
        super::quantize(input, scale, out);
    }

    #[target_feature(enable = "avx2")]
    pub fn dot(left: &[f32], right: &[f32]) -> f32 {
        super::dot(left, right)
    }

    #[target_feature(enable = "avx2")]
    pub fn add_scaled(out: &mut [f32], input: &[f32], scale: f32) {
        super::add_scaled(out, input, scale);
    }

    #[target_feature(enable = "avx2")]
    pub fn softmax(values: &mut [f32]) {
        super::softmax(values);
    }

    #[target_feature(enable = "avx2")]
    pub fn total(values: &[f32]) -> f32 {
        super::total(values)
    }

    #[target_feature(enable = "avx2")]
    pub fn sigmoid(values: &mut [f32]) {
        super::sigmoid(values);
    }

    #[target_feature(enable = "avx2")]
    pub fn normalize(values: &mut [f32], scale: &[f32], bias: &[f32]) {
        super::normalize(values, scale, bias);
    }
}

#[cfg(target_arch = "aarch64")]
mod arm {
    use std::arch::aarch64::*;

    #[target_feature(enable = "neon")]
    pub fn dot4(input: &[i8], rows: [&[i8]; 4]) -> [i32; 4] {
        let mut sums = [vdupq_n_s32(0); 4];
        let whole = input.len() / 16 * 16;
        for at in (0..whole).step_by(16) {
            let left = unsafe { vld1q_s8(input.as_ptr().add(at)) };
            for (sum, row) in sums.iter_mut().zip(rows) {
                debug_assert!(at + 16 <= row.len());
                let right = unsafe { vld1q_s8(row.as_ptr().add(at)) };
                let low = vmull_s8(vget_low_s8(left), vget_low_s8(right));
                let high = vmull_high_s8(left, right);
                *sum = vpadalq_s16(vpadalq_s16(*sum, low), high);
            }
        }
        let mut out = sums.map(|sum| vaddvq_s32(sum));
        for (out, row) in out.iter_mut().zip(rows) {
            *out += super::dot_tail(&input[whole..], &row[whole..]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: &mut u32) -> i8 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*seed >> 24) as i32 - 128).clamp(-127, 127) as i8
    }

    #[test]
    fn every_kernel_agrees_with_plain_arithmetic() {
        let mut seed = 7;
        for length in [0, 1, 31, 32, 33, 256, 390, 1536] {
            let mut row = || (0..length).map(|_| noise(&mut seed)).collect::<Vec<_>>();
            let (input, a, b, c, d) = (row(), row(), row(), row(), row());
            let rows = [&a[..], &b[..], &c[..], &d[..]];
            let plain = Kernel::Portable.dot4(&input, rows);
            assert_eq!(Kernel::best().dot4(&input, rows), plain, "length {length}");
        }
    }

    #[test]
    fn the_largest_products_do_not_overflow() {
        for (left, right) in [(127, 127), (-127, 127), (127, -127), (-127, -127)] {
            let input = [left as i8; 2048];
            let row = [right as i8; 2048];
            let sums = Kernel::best().dot4(&input, [&row; 4]);
            assert_eq!(sums, [left * right * 2048; 4]);
        }
    }

    #[test]
    fn the_likeliest_words_come_first() {
        let mut scores = vec![0.0; 100];
        (scores[17], scores[63], scores[99]) = (5.0, 7.0, 6.0);
        let best = Kernel::best().likeliest(&scores, 3);
        assert_eq!(
            best.iter().map(|best| best.0).collect::<Vec<_>>(),
            [63, 99, 17]
        );
        assert!(best.iter().all(|best| best.1 < 0.0));
        assert_eq!(best, Kernel::Portable.likeliest(&scores, 3));
        assert!(Kernel::best().likeliest(&[f32::NAN; 9], 3).is_empty());
    }

    #[test]
    fn the_exponent_is_close_enough() {
        for step in -800..800 {
            let value = step as f32 / 10.0;
            let ratio = exp(value) / value.exp();
            assert!((ratio - 1.0).abs() < 1e-4, "{value}: {ratio}");
        }
    }
}
