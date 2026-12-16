use crate::features::{ENCODER, FEATURES, GLOBAL_CHANNELS, SLOT_CHANNELS};
use crate::rules::SLOTS;

const WEIGHTS: &[u8] = include_bytes!("net.ptav");
const VERSION: u32 = 1;
const LAYERS: usize = 6;
const TABLE: usize = 20;
const HEAD: usize = 50;
const GLOBAL_INPUTS: usize = 96;
const LEADS: usize = 49;
const POOL_STEP: f32 = 262_144.0;
const LN_2_HIGH: f32 = 0.693_145_75;
const LN_2_LOW: f32 = 1.428_606_8e-6;
pub(crate) const LOGIT_STEP: f32 = 32_512.0;

const fn u32_at(at: usize) -> u32 {
    u32::from_le_bytes([
        WEIGHTS[at],
        WEIGHTS[at + 1],
        WEIGHTS[at + 2],
        WEIGHTS[at + 3],
    ])
}

const fn u64_at(at: usize) -> u64 {
    (u32_at(at) as u64) | ((u32_at(at + 4) as u64) << 32)
}

const fn fnv(bytes: &[u8], end: usize) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut at = 0;
    while at < end {
        hash = (hash ^ bytes[at] as u64).wrapping_mul(0x0100_0000_01b3);
        at += 1;
    }

    hash
}

const fn rows(layer: usize) -> usize {
    u32_at(TABLE + 8 * layer) as usize
}

const fn cols(layer: usize) -> usize {
    u32_at(TABLE + 8 * layer + 4) as usize
}

const fn offsets() -> [usize; LAYERS + 1] {
    let mut at = [TABLE + 8 * LAYERS; LAYERS + 1];
    let mut layer = 0;
    while layer < LAYERS {
        at[layer + 1] = at[layer] + 4 * rows(layer) * cols(layer);
        layer += 1;
    }

    at
}

const SLOT_WIDTH: usize = cols(0);
const TRUNK_IN: usize = GLOBAL_INPUTS + 2 * SLOT_WIDTH;
const WIDTH: usize = cols(2);
const HALF: usize = cols(4);
const OFFSETS: [usize; LAYERS + 1] = offsets();
const END: usize = OFFSETS[LAYERS];

const _: () = assert!(
    u32_at(0) == u32::from_le_bytes(*b"PTAV")
        && u32_at(4) == VERSION
        && u64_at(8) == fnv(ENCODER, ENCODER.len())
        && u32_at(16) as usize == LAYERS
        && rows(0) == SLOT_CHANNELS + 1
        && rows(1) == SLOT_WIDTH + 1
        && cols(1) == SLOT_WIDTH
        && rows(2) == TRUNK_IN + 1
        && rows(3) == WIDTH + 1
        && cols(3) == WIDTH
        && rows(4) == WIDTH + 1
        && rows(5) == HALF + 1
        && cols(5) == HEAD
        && WEIGHTS.len() == END + 8
        && u64_at(END) == fnv(WEIGHTS, END)
);

struct Layer<const IN: usize, const OUT: usize> {
    weight: [[f32; OUT]; IN],
    bias: [f32; OUT],
}

const fn layer<const IN: usize, const OUT: usize>(index: usize) -> Layer<IN, OUT> {
    let at = OFFSETS[index];
    let mut layer = Layer {
        weight: [[0.0; OUT]; IN],
        bias: [0.0; OUT],
    };
    let mut row = 0;
    while row <= IN {
        let mut col = 0;
        while col < OUT {
            let value = f32::from_bits(u32_at(at + 4 * (row * OUT + col)));
            if row == IN {
                layer.bias[col] = value;
            } else {
                layer.weight[row][col] = value;
            }

            col += 1;
        }

        row += 1;
    }

    layer
}

impl<const IN: usize, const OUT: usize> Layer<IN, OUT> {
    fn apply(&self, input: &[f32; IN], activate: bool) -> [f32; OUT] {
        let mut out = self.bias;
        for (&x, row) in input.iter().zip(&self.weight) {
            for (sum, &w) in out.iter_mut().zip(row) {
                *sum += x * w;
            }
        }

        if activate {
            for value in &mut out {
                *value = silu(*value);
            }
        }

        out
    }
}

struct Net {
    embed: Layer<SLOT_CHANNELS, SLOT_WIDTH>,
    mix: Layer<SLOT_WIDTH, SLOT_WIDTH>,
    first: Layer<TRUNK_IN, WIDTH>,
    second: Layer<WIDTH, WIDTH>,
    third: Layer<WIDTH, HALF>,
    head: Layer<HALF, HEAD>,
}

static NET: Net = Net {
    embed: layer(0),
    mix: layer(1),
    first: layer(2),
    second: layer(3),
    third: layer(4),
    head: layer(5),
};

fn global_channel(channel: usize) -> Option<usize> {
    match channel {
        0..80 => Some(channel),
        80..90 => Some(channel + 49),
        90..92 => Some(channel + 51),
        92 => Some(140),
        93 => Some(143),
        _ => None,
    }
}

/// The logit of the next player's win chance for an afterstate.
pub(crate) fn logit(g: &[u8; FEATURES]) -> f32 {
    let byte = |at: usize| f32::from(g[at]) * (1.0 / 64.0);
    let mut input = [0.0f32; TRUNK_IN];
    for (channel, value) in input.iter_mut().take(GLOBAL_INPUTS).enumerate() {
        *value = global_channel(channel).map_or(0.0, byte);
    }

    let mut sum = [0.0f32; SLOT_WIDTH];
    let mut max = [-1.0e6f32; SLOT_WIDTH];
    for slot in 0..SLOTS {
        let at = GLOBAL_CHANNELS + SLOT_CHANNELS * slot;
        if g[at] == 0 {
            for p in &mut max {
                *p = p.max(0.0);
            }

            continue;
        }

        let local: [f32; SLOT_CHANNELS] = std::array::from_fn(|k| byte(at + k));
        let token = NET.mix.apply(&NET.embed.apply(&local, true), true);
        for ((s, p), &v) in sum.iter_mut().zip(&mut max).zip(&token) {
            *s += (v * POOL_STEP).round_ties_even();
            *p = p.max(v);
        }
    }

    for (value, &s) in input[GLOBAL_INPUTS..].iter_mut().zip(&sum) {
        *value = s * (0.25 / POOL_STEP);
    }

    input[GLOBAL_INPUTS + SLOT_WIDTH..].copy_from_slice(&max);
    let out = NET.head.apply(
        &NET.third.apply(
            &NET.second.apply(&NET.first.apply(&input, true), true),
            true,
        ),
        false,
    );

    let target = (1..LEADS).rfind(|&k| g[80 + k] != 0).unwrap_or(0);
    let mut value = out[0];
    for k in 24..target {
        value += increment(out[k + 2]);
    }

    for k in (target + 1..=24).rev() {
        value -= increment(out[k + 1]);
    }

    value
}

fn increment(raw: f32) -> f32 {
    let shifted = raw - 2.0;
    let soft = if shifted > 20.0 {
        shifted
    } else {
        ln_1p(exp(shifted))
    };
    soft + 0.001
}

fn silu(x: f32) -> f32 {
    x / (1.0 + exp(-x))
}

/// `e^x` without the platform's math library, to avoid machine specific implementations
/// rounding differently.
pub(crate) fn exp(x: f32) -> f32 {
    const SHIFT: f32 = 12_582_912.0;
    if x > 88.0 {
        return f32::INFINITY;
    }

    if x < -87.0 {
        return 0.0;
    }

    let k = (x * std::f32::consts::LOG2_E + SHIFT) - SHIFT;
    let r = x - k * LN_2_HIGH - k * LN_2_LOW;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r / 5040.0))))));
    let scale = f32::from_bits(
        (k + SHIFT)
            .to_bits()
            .wrapping_sub(SHIFT.to_bits())
            .wrapping_add(127)
            << 23,
    );
    p * scale
}

fn ln_1p(y: f32) -> f32 {
    let u = 1.0 + y;
    if u <= 1.0 {
        return y;
    }

    let bits = u.to_bits();
    let mut exponent = f32::from(u16::try_from(bits >> 23).unwrap_or(127)) - 127.0;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > std::f32::consts::SQRT_2 {
        m *= 0.5;
        exponent += 1.0;
    }

    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let ln_m = 2.0 * s * (1.0 + s2 * (1.0 / 3.0 + s2 * (0.2 + s2 * (1.0 / 7.0 + s2 / 9.0))));
    let ln_u = exponent * LN_2_HIGH + (exponent * LN_2_LOW + ln_m);
    ln_u * (y / (u - 1.0))
}

pub(crate) fn chance(step: f64) -> f64 {
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    let x = (-step / f64::from(LOGIT_STEP)).clamp(-700.0, 700.0);
    let k = (x * std::f64::consts::LOG2_E + SHIFT) - SHIFT;
    let r = x - k * 6.931_471_803_691_238e-1 - k * 1.908_214_929_270_587_7e-10;
    let p = (1..=13)
        .rev()
        .fold(1.0, |acc, n| 1.0 + r * acc / f64::from(n));
    let scale = f64::from_bits(
        (k + SHIFT)
            .to_bits()
            .wrapping_sub(SHIFT.to_bits())
            .wrapping_add(1023)
            << 52,
    );
    1.0 / (1.0 + p * scale)
}
