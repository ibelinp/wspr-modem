//! Are the odds the decoder gives true? usage: calibrate SNR SPREAD_HZ WINDOWS    (SNR -99: noise only)
//! Accepts everything with odds above 1:1 and counts how much of it was right.
use wspr::{decode::*, simulate::*};
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let cfg = Config { sure: -8.0, ..Config::default() };
    let mut bins = [[0; 2]; 9];
    for w in 0..a[2] as u64 {
        let mut r = Random::new(77_000 + w);
        let s: Vec<Signal> = (0..if a[0] < -90.0 { 0 } else { 8 }).map(|i| Signal { bits: message(&mut r), snr_db: a[0], freq_hz: 1411.0 + 24.0 * i as f64, dt: r.between(-0.7, 1.5), drift_hz_min: r.between(-1.0, 1.0), spread_hz: a[1] }).collect();
        for g in decode(&audio(&s, &mut r), &cfg, &Heard::default()) { bins[((g.odds + 8.0) / 4.0).clamp(0.0, 8.0) as usize][s.iter().any(|s| s.bits == g.bits) as usize] += 1 }
    }
    println!("SNR {} spread {}: odds 2^x, wrong, right", a[0], a[1]);
    for (i, b) in bins.iter().enumerate() { println!("  {:4} to {:4}  {:5} {:5}", 4 * i as i32 - 8, 4 * i as i32 - 4, b[0], b[1]) }
}
