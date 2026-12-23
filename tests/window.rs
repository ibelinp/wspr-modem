//! From messages through noise and back.
use wspr::{decode::*, protocol::Message, simulate::*};

#[test]
fn weak_loud_early_late_and_drifting() {
    let mut r = Random::new(1);
    let list = [("K1ABC FN42 37", -28.0, 1410.0, -1.0, 0.0), ("PJ4/K1ABC 37", -27.0, 1450.0, 3.0, 2.0), ("<PJ4/K1ABC> FK52UD 37", -20.0, 1500.0, 0.0, -3.0), ("G4JNT IO90 23", 5.0, 1550.0, 0.5, 0.0), ("9A1A JN75 0", -15.0, 1556.0, 0.5, 0.0), ("W1AW FN31 40", -24.0, 1590.0, 7.8, 0.0)];
    let s: Vec<Signal> = list.iter().map(|l| Signal { bits: Message::parse(l.0).unwrap().pack().unwrap(), snr_db: l.1, freq_hz: l.2, dt: l.3, drift_hz_min: l.4, spread_hz: 0.0 }).collect();
    let got = decode(&audio(&s, &mut r), &Config::default(), &Heard::default());
    assert_eq!(got.len(), s.len(), "{got:?}");
    for s in &s {
        let g = got.iter().find(|g| g.bits == s.bits).unwrap();
        assert!((g.dt as f64 - s.dt).abs() < 0.1 && (g.freq_hz as f64 - s.freq_hz).abs() < 0.2 && (g.drift_hz_min as f64 - s.drift_hz_min).abs() < 0.3 && (g.snr_db as f64 - s.snr_db).abs() < 1.0, "{g:?}");
    }
}

#[test]
fn nothing_from_noise_or_silence() {
    for seed in 0..4 { assert!(decode(&audio(&[], &mut Random::new(seed)), &Config::default(), &Heard::default()).is_empty()) }
    for x in [vec![0.0; 1_440_000], vec![], vec![1.0; 1000]] { assert!(decode(&x, &Config::default(), &Heard::default()).is_empty()) }
}

#[test]
fn fast_fading_and_a_crowd() {
    let mut r = Random::new(7);
    let mut run = |n: usize, snr: f64, spread: f64| {
        let s: Vec<Signal> = (0..n).map(|i| Signal { bits: message(&mut r), snr_db: snr, freq_hz: 1405.0 + 190.0 * i as f64 / n as f64, dt: r.between(-0.5, 1.0), drift_hz_min: 0.0, spread_hz: spread }).collect();
        let got = decode(&audio(&s, &mut r), &Config::default(), &Heard::default());
        assert!(got.iter().all(|g| s.iter().any(|s| s.bits == g.bits)));
        got.len()
    };
    assert_eq!(run(8, -20.0, 1.0), 8);
    assert!(run(40, -12.0, 0.1) >= 36);                             // 4.75 Hz apart, each 6 Hz wide
}

/// A narrow filter in the receiver, wide enough for the signals: they are all found, and the reports stay right.
#[test]
fn narrow_receiver_filters() {
    use rustfft::{num_complex::Complex32 as C, FftPlanner};
    let mut r = Random::new(50);
    let s: Vec<Signal> = [1465.0, 1500.0, 1535.0].iter().map(|&f| Signal { bits: message(&mut r), snr_db: -18.0, freq_hz: f, dt: 0.3, drift_hz_min: 0.0, spread_hz: 0.0 }).collect();
    let x = audio(&s, &mut r);
    let n = x.len();
    let mut planner = FftPlanner::new();
    for (low, high) in [(0, 6000), (1375, 1625), (1400, 1650), (1300, 1550), (1450, 1550)] {
        let mut y: Vec<C> = x.iter().map(|&v| C::new(v, 0.0)).collect();
        planner.plan_fft_forward(n).process(&mut y);
        for (k, v) in y.iter_mut().enumerate() { let f = k.min(n - k) / 120; if f < low || f > high { *v = C::new(0.0, 0.0) } }
        planner.plan_fft_inverse(n).process(&mut y);
        let got = decode(&y.iter().map(|v| (v.re / n as f32).round()).collect::<Vec<_>>(), &Config::default(), &Heard::default());
        assert_eq!(got.len(), s.len(), "{low} to {high} Hz: {got:?}");
        for s in &s { let g = got.iter().find(|g| g.bits == s.bits).unwrap(); assert!((g.snr_db as f64 - s.snr_db).abs() < 1.5, "{low} to {high} Hz: {g:?}") }
    }
}
