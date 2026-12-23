//! Share of messages decoded at each signal level. usage: sensitivity SPREAD_HZ SNR_FROM SNR_TO STEP WINDOWS
//! Each window has 8 signals at least 22 Hz apart, with random start, frequency and drift.
use wspr::{decode::*, simulate::*};
fn main() {
    let cfg = Config { width: std::env::var("WIDTH").map_or(1500, |v| v.parse().unwrap()), ..Config::default() };
    let a: Vec<f64> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let mut snr = a[1];
    while snr >= a[2] - 1e-6 {
        let (mut right, mut wrong, mut sent, mut time, mut off) = (0, 0, 0, 0.0, [0f64; 4]);
        for w in 0..a[4] as u64 {
            let mut r = Random::new(1000 * w + (-snr * 10.0) as u64);
            let s: Vec<Signal> = (0..8).map(|i| Signal { bits: message(&mut r), snr_db: snr, freq_hz: 1411.0 + 24.0 * i as f64 + r.between(0.0, 2.0), dt: r.between(-0.7, 1.5), drift_hz_min: r.between(-1.0, 1.0), spread_hz: a[0] }).collect();
            let x = audio(&s, &mut r);
            // HEARD=1: these stations and 200 others were heard before
            let mut heard = Heard::default();
            if std::env::var("HEARD").is_ok() { for b in s.iter().map(|s| s.bits).chain((0..200).map(|_| message(&mut r))) { heard.add(b, 0.0) } }
            let t = std::time::Instant::now();
            let got = decode(&x, &cfg, &heard);
            time += t.elapsed().as_secs_f64();
            sent += s.len();
            for g in &got { match s.iter().find(|s| s.bits == g.bits) { Some(s) => { right += 1; for (o, d) in off.iter_mut().zip([g.snr_db as f64 - s.snr_db, g.dt as f64 - s.dt, g.freq_hz as f64 - s.freq_hz, g.drift_hz_min as f64 - s.drift_hz_min]) { *o += if (d * 0.0) == 0.0 { d } else { 0.0 } } }, None => { wrong += 1; println!("   wrong: {} {:.1} dB odds {:.1}", g.message, g.snr_db, g.odds) } } }
        }
        println!("spread {} Hz  {snr:6.1} dB  {:3.0}% of {sent}  wrong {wrong}  mean error: {:+.1} dB {:+.2} s {:+.2} Hz {:+.2} Hz/min  {:.2} s each", a[0], 100.0 * right as f64 / sent as f64, off[0] / right.max(1) as f64, off[1] / right.max(1) as f64, off[2] / right.max(1) as f64, off[3] / right.max(1) as f64, time / a[4]);
        snr -= a[3];
    }
}
