//! Test signals: WSPR through noise and fading, for measuring the decoder.
use crate::{decode::RATE, protocol::{tones, SYMBOLS}};
use std::f64::consts::PI;

/// xoshiro256++, so that every test can be repeated.
pub struct Random([u64; 4]);
impl Random {
    pub fn new(seed: u64) -> Self {
        let mut s = seed;
        Random(std::array::from_fn(|_| { s = s.wrapping_add(0x9E3779B97F4A7C15); let z = (s ^ s >> 30).wrapping_mul(0xBF58476D1CE4E5B9); let z = (z ^ z >> 27).wrapping_mul(0x94D049BB133111EB); z ^ z >> 31 }))
    }
    pub fn bits(&mut self) -> u64 {
        let s = &mut self.0;
        let r = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0]; s[3] ^= s[1]; s[1] ^= s[2]; s[0] ^= s[3]; s[2] ^= t; s[3] = s[3].rotate_left(45);
        r
    }
    pub fn unit(&mut self) -> f64 { (self.bits() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.unit() }
    /// Two independent normal values.
    pub fn normal(&mut self) -> (f64, f64) { let (r, a) = ((-2.0 * (1.0 - self.unit()).ln()).sqrt(), 2.0 * PI * self.unit()); (r * a.cos(), r * a.sin()) }
}

pub struct Signal { pub bits: u64, pub snr_db: f64, pub freq_hz: f64, pub dt: f64, pub drift_hz_min: f64, /// Doppler spread in Hz, 0 for a steady path.
    pub spread_hz: f64 }

/// Two minutes of noise with a level of 1000 in 16-bit terms, and the signals in it.
pub fn audio(signals: &[Signal], rng: &mut Random) -> Vec<f32> {
    let n = 120 * RATE;
    let level = 1000.0;
    let mut x = Vec::with_capacity(n + 1);
    while x.len() < n { let (a, b) = rng.normal(); x.push(a * level); x.push(b * level) }
    x.truncate(n);
    for s in signals {
        // noise of variance v over 6000 Hz has v * 2500 / 6000 in 2500 Hz
        let amp = (2.0 * level * level * 2500.0 / (RATE as f64 / 2.0) * 10f64.powf(s.snr_db / 10.0)).sqrt();
        let (tone, symbol) = (tones(s.bits), 8192.0);
        // fading: many weak paths, each with its own Doppler shift, spread as a bell curve of this width (2 sigma)
        let paths: Vec<(f64, f64, f64)> = (0..if s.spread_hz > 0.0 { 24 } else { 0 }).map(|_| { let g = rng.normal(); let d = rng.normal().0; (g.0 / 48f64.sqrt(), g.1 / 48f64.sqrt(), d * s.spread_hz / 2.0) }).collect();
        let start = ((1.0 + s.dt) * RATE as f64).round() as isize;
        let mut phase = rng.unit();
        let (mut gain, count) = ((1.0, 0.0), (SYMBOLS as f64 * symbol) as usize);
        for i in 0..count {
            let t = (i as f64 - count as f64 / 2.0) / RATE as f64;
            phase += (s.freq_hz + s.drift_hz_min / 60.0 * t + (tone[i / 8192] as f64 - 1.5) * RATE as f64 / symbol) / RATE as f64;
            if !paths.is_empty() && i % 64 == 0 { gain = paths.iter().fold((0.0, 0.0), |g, p| { let (y, x) = (2.0 * PI * p.2 * t).sin_cos(); (g.0 + p.0 * x - p.1 * y, g.1 + p.0 * y + p.1 * x) }) }
            let at = start + i as isize;
            if (0..n as isize).contains(&at) { let (y, c) = (2.0 * PI * phase.fract()).sin_cos(); x[at as usize] += amp * (gain.0 * c - gain.1 * y) }
        }
    }
    x.into_iter().map(|v| v as f32).collect()
}

/// An ordinary message with a made-up callsign.
pub fn message(rng: &mut Random) -> u64 {
    loop {
        let mut p = |n: u64| (rng.bits() % n) as u8;
        let l = |v: u8| (b'A' + v) as char;
        let t = format!("{}{}{}{}{} {}{}{}{} {}", l(p(26)), p(10), l(p(26)), l(p(26)), l(p(26)), l(p(18)), l(p(18)), p(10), p(10), [0, 3, 7, 10, 13, 17, 20, 23, 27, 30, 33, 37][p(12) as usize]);
        if let Some(b) = crate::protocol::Message::parse(&t).and_then(|m| m.pack()) { return b }
    }
}
