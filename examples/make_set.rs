//! Recordings with random stations, and the list of what is in them, to compare decoders on.
//! usage: make_set DIR WINDOWS SIGNALS SNR_LOW SNR_HIGH SPREAD_HZ [DRIFT [NEAR]]     drift is up to 1 Hz a minute either way unless given
//! 8 signals or fewer are kept apart; more are put at random places in the 200 Hz. With NEAR they come in groups of 3, within so many Hz
//! and starting at nearly the same time, as stations with a good clock do.
use wspr::{protocol::Message, simulate::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<f64> = a[1..].iter().map(|v| v.parse().unwrap()).collect();
    let drift = n.get(5).copied().unwrap_or(1.0);
    let near = n.get(6).copied();
    let mut truth = String::new();
    for w in 0..n[0] as u64 {
        let mut r = Random::new(123_000 + w);
        let s: Vec<Signal> = (0..n[1] as usize).map(|i| Signal { bits: message(&mut r), snr_db: r.between(n[2], n[3]), freq_hz: if let Some(near) = near { 1411.0 + 24.0 * (i / 3) as f64 + r.between(-near / 2.0, near / 2.0) } else if n[1] > 8.0 { r.between(1403.0, 1597.0) } else { 1411.0 + 24.0 * i as f64 },
            dt: if near.is_some() { r.between(-0.1, 0.3) } else { r.between(-0.7, 1.5) }, drift_hz_min: r.between(-drift, drift), spread_hz: n[4] }).collect();
        let x: Vec<u8> = audio(&s, &mut r).iter().flat_map(|v| (v.clamp(-32768.0, 32767.0) as i16).to_le_bytes()).collect();
        let mut f = b"RIFF".to_vec();
        f.extend((36 + x.len() as u32).to_le_bytes()); f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); f.extend(12000u32.to_le_bytes()); f.extend(24000u32.to_le_bytes()); f.extend(b"\x02\0\x10\0data"); f.extend((x.len() as u32).to_le_bytes()); f.extend(x);
        let name = format!("260101_{:02}{:02}", w / 30, w % 30 * 2);
        std::fs::write(format!("{}/{name}.wav", a[0]), f).unwrap();
        for s in &s { let Some(Message::Plain { call, grid, dbm }) = Message::unpack(s.bits) else { unreachable!() }; truth += &format!("{name} {:.2} {:.1} {call} {grid} {dbm}\n", s.snr_db, s.freq_hz); }
    }
    std::fs::write(format!("{}/truth.txt", a[0]), truth).unwrap();
}
