//! Stations heard before now send another power (first half) or another locator (second half). Does the decoder claim the old message?
//! usage: changed SNR WINDOWS
use wspr::{decode::*, protocol::Message, simulate::*};
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let (mut old, mut new, mut other) = ([0; 2], [0; 2], 0);
    for w in 0..a[1] as u64 {
        let mut r = Random::new(9000 + w);
        let mut heard = Heard::default();
        let mut s = vec![];
        for i in 0..8 {
            let was = message(&mut r);
            heard.add(was, 0.0);
            let bits = loop { let Some(Message::Plain { call, mut grid, mut dbm }) = Message::unpack(was) else { unreachable!() };
                if i < 4 { dbm = [0, 3, 7, 10, 13, 17, 20, 23][(r.bits() % 8) as usize] } else { grid = format!("{}{}", &grid[..2], 10 + r.bits() % 90) }
                let b = Message::Plain { call, grid, dbm }.pack().unwrap(); if b != was { break b } };
            s.push((was, Signal { bits, snr_db: a[0], freq_hz: 1411.0 + 24.0 * i as f64, dt: r.between(-0.7, 1.5), drift_hz_min: 0.0, spread_hz: 0.0 }));
        }
        let (was, s): (Vec<u64>, Vec<Signal>) = s.into_iter().unzip();
        for g in decode(&audio(&s, &mut r), &Config::default(), &heard) {
            if let Some(i) = s.iter().position(|s| s.bits == g.bits) { new[i / 4] += 1 } else if let Some(i) = was.iter().position(|&b| b == g.bits) { old[i / 4] += 1 } else { other += 1 }
        }
    }
    println!("{} dB, power / locator changed: {new:?} right, {old:?} old message claimed, {other} other wrong, of {} each", a[0], 4.0 * a[1]);
}
