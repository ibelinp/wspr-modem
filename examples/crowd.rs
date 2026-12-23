//! A busy band: signals at random places in the 200 Hz, their levels spread evenly over a range.
//! usage: crowd SIGNALS SNR_LOW SNR_HIGH SPREAD_HZ WINDOWS
use wspr::{decode::*, simulate::*};
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let (mut sent, mut got, mut wrong, mut time) = ([0; 6], [0; 6], 0, 0.0);
    let part = |snr: f64| ((snr - a[1]) / (a[2] - a[1]) * 5.0).clamp(0.0, 4.0) as usize;
    for w in 0..a[4] as u64 {
        let mut r = Random::new(5000 + w);
        let s: Vec<Signal> = (0..a[0] as usize).map(|_| Signal { bits: message(&mut r), snr_db: r.between(a[1], a[2]), freq_hz: r.between(1403.0, 1597.0), dt: r.between(-0.7, 1.5), drift_hz_min: r.between(-1.0, 1.0), spread_hz: a[3] }).collect();
        let x = audio(&s, &mut r);
        let t = std::time::Instant::now();
        let d = decode(&x, &Config { passes: std::env::var("PASSES").map_or(3, |v| v.parse().unwrap()), ..Config::default() }, &Heard::default());
        time += t.elapsed().as_secs_f64();
        for s in &s { sent[part(s.snr_db)] += 1; got[part(s.snr_db)] += d.iter().any(|g| g.bits == s.bits) as usize }
        wrong += d.iter().filter(|g| !s.iter().any(|s| s.bits == g.bits)).count();
    }
    println!("{} signals, {} to {} dB, spread {} Hz: decoded by level {:?} %, wrong {wrong}, {:.2} s each", a[0], a[1], a[2], a[3], (0..5).map(|i| 100 * got[i] / sent[i].max(1)).collect::<Vec<_>>(), time / a[4]);
}
