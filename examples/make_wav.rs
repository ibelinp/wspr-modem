//! A recording to try the decoder on. usage: make_wav OUT.wav SNR_DB "MESSAGE" ...
use wspr::{protocol::Message, simulate::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s: Vec<Signal> = a[2..].iter().enumerate().map(|(i, m)| Signal { bits: Message::parse(m).expect("message").pack().unwrap(), snr_db: a[1].parse().unwrap(), freq_hz: 1420.0 + 30.0 * i as f64, dt: 0.3, drift_hz_min: 0.0, spread_hz: 0.0 }).collect();
    let x: Vec<u8> = audio(&s, &mut Random::new(a.len() as u64)).iter().flat_map(|v| (v.clamp(-32768.0, 32767.0) as i16).to_le_bytes()).collect();
    let mut f = b"RIFF".to_vec();
    f.extend((36 + x.len() as u32).to_le_bytes()); f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); f.extend(12000u32.to_le_bytes()); f.extend(24000u32.to_le_bytes()); f.extend(b"\x02\0\x10\0data"); f.extend((x.len() as u32).to_le_bytes()); f.extend(x);
    std::fs::write(&a[0], f).unwrap();
}
