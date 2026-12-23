use std::{collections::VecDeque, io::Read, process::exit, sync::mpsc, time::{SystemTime, UNIX_EPOCH}};
use wspr::{decode::{decode, Config, Heard, Spot, RATE}, protocol::{tones, Calls, Message}};

const USAGE: &str = "Sends and receives WSPR.

  wspr-modem RECORDING.wav ...             two minutes each, from an even minute on. 12000 Hz, 16 bits, mono
  SOURCE | wspr-modem -                    live audio: raw 16-bit samples at 12000 Hz. The computer's clock must be right
  wspr-modem --tones \"K1ABC FN42 37\"      the 162 tones of a message
  wspr-modem --send OUT.wav \"K1ABC FN42 37\"   the audio to transmit, 1500 Hz unless --at is given. Start it on an even minute

  --at HZ         with --send: audio frequency, 1400 to 1600
  --json          one JSON object per line
  --no-memory     judge every message on its own, as if no station had been heard before
  --start UNIX    with -: the time of the first sample, instead of the clock. For recordings
  --width N       effort of the decoder, 1500 unless given. More finds a little more

Set the radio to upper sideband on the usual WSPR dial frequency, such as 14.0956 MHz.
Columns: UTC, signal to noise in dB, seconds late, audio frequency, drift in Hz a minute, message.";
const WINDOW: usize = 120 * RATE;
const DAY: f64 = 86400.0;

struct Station { cfg: Config, heard: Heard, calls: Calls, json: bool, memory: bool }
impl Station {
    /// `unix`: the even minute, if known.
    fn window(&mut self, audio: &[f32], unix: Option<f64>, label: &str) {
        let t = unix.unwrap_or(0.0);
        self.heard.forget_before(t - DAY);
        let spots = if self.memory { decode(audio, &self.cfg, &self.heard) } else { decode(audio, &self.cfg, &Heard::default()) };
        for s in &spots { self.calls.learn(&s.message); self.heard.add(s.bits, t) }
        for s in &spots { println!("{}", self.line(s, unix, label)) }
    }
    fn line(&self, s: &Spot, unix: Option<f64>, label: &str) -> String {
        let text = self.calls.text(&s.message);
        if self.json {
            let when = unix.map_or(format!("\"file\":{:?}", label), |t| format!("\"unix\":{t:.0}"));
            return format!("{{{when},\"snr_db\":{:.1},\"dt\":{:.2},\"freq_hz\":{:.2},\"drift_hz_min\":{:.2},\"spread_hz\":{:.1},\"odds_log2\":{:.0},\"message\":\"{text}\"}}", s.snr_db, s.dt, s.freq_hz, s.drift_hz_min, s.spread_hz, s.odds);
        }
        format!("{label} {:5.0} {:5.1} {:7.1} {:4.1}  {text}", s.snr_db, s.dt, s.freq_hz, s.drift_hz_min)
    }
}
fn clock(t: f64) -> String { let m = (t / 60.0) as u64 % 1440; format!("{:02}{:02}", m / 60, m % 60) }

/// Samples of a WAV file.
fn wav(path: &str) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let u = |at: usize, n: usize| b.get(at..at + n).map_or(0, |s| s.iter().rev().fold(0usize, |v, &x| v << 8 | x as usize));
    if b.get(..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") { return Err(format!("{path}: not a WAV file")) }
    let (mut at, mut good) = (12, false);
    while at + 8 <= b.len() {
        let size = u(at + 4, 4);
        match &b[at..at + 4] {
            b"fmt " => good = (u(at + 10, 2), u(at + 12, 4), u(at + 22, 2)) == (1, RATE, 16),
            b"data" if good => return Ok(b[at + 8..(at + 8 + size).min(b.len())].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32).collect()),
            b"data" => return Err(format!("{path}: must be 12000 Hz, 16 bits, mono")),
            _ => {}
        }
        at = at.saturating_add(8 + size + size % 2);
    }
    Err(format!("{path}: no audio in it"))
}

/// Audio without an end. `start`: Unix time of the first sample, or none to go by the clock.
fn live(mut station: Station, start: Option<f64>) -> Result<(), String> {
    let (send, todo) = mpsc::channel::<(Vec<f32>, f64)>();
    let worker = std::thread::spawn(move || for (audio, t) in todo { station.window(&audio, Some(t), &clock(t)) });
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let (mut input, mut raw) = (std::io::stdin().lock(), [0u8; 4800]);
    let (mut held, mut first, mut total, mut rest) = (VecDeque::<f32>::new(), 0u64, 0u64, 0usize);
    // audio can only arrive late, never early: of the last two minutes, the block that came soonest tells the time best
    let mut offsets = VecDeque::<f64>::new();
    let mut due: Option<f64> = None;
    loop {
        let n = input.read(&mut raw[rest..]).map_err(|e| e.to_string())?;
        let end = n == 0;
        let have = rest + n;
        for c in raw[..have / 2 * 2].chunks_exact(2) { held.push_back(i16::from_le_bytes([c[0], c[1]]) as f32) }
        total += (have / 2) as u64;
        rest = have % 2;
        if rest == 1 { raw[0] = raw[have - 1] }
        let zero = start.unwrap_or_else(|| { offsets.push_back(now() - total as f64 / RATE as f64); if offsets.len() > 600 { offsets.pop_front(); } offsets.iter().copied().fold(f64::MAX, f64::min) });
        let time = zero + total as f64 / RATE as f64;
        let mut t = due.unwrap_or(((zero - 10.0) / 120.0).ceil() * 120.0);          // a window that lacks its first seconds is still worth trying
        while time >= t + 118.0 || (end && time >= t + 60.0) {
            let at = ((t - zero) * RATE as f64).round() as i64 - first as i64;
            let audio: Vec<f32> = (at..at + WINDOW as i64).map(|i| usize::try_from(i).ok().and_then(|i| held.get(i)).copied().unwrap_or(0.0)).collect();
            send.send((audio, t)).map_err(|e| e.to_string())?;
            t += 120.0;
        }
        due = Some(t);
        let old = (((t - zero) * RATE as f64) as i64 - first as i64 - RATE as i64).clamp(0, held.len() as i64) as usize;
        held.drain(..old);
        first += old as u64;
        if end { break }
    }
    drop(send);
    worker.join().map_err(|_| "the decoder stopped".to_string())
}

fn message(text: &str) -> Result<u64, String> {
    Message::parse(text).and_then(|m| m.pack()).ok_or("not a WSPR message. Examples: \"K1ABC FN42 37\", \"PJ4/K1ABC 37\", \"<PJ4/K1ABC> FK52UD 37\"".into())
}

/// Two minutes of audio with one message, for a transmitter that takes sound.
fn send(path: &str, bits: u64, hz: f64) -> Result<(), String> {
    let (tone, symbol, mut phase) = (tones(bits), 8192, 0f64);
    let mut f = Vec::with_capacity(44 + 2 * WINDOW);
    let size = 2 * WINDOW as u32;
    f.extend(b"RIFF"); f.extend((36 + size).to_le_bytes()); f.extend(b"WAVEfmt "); f.extend(16u32.to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(1u16.to_le_bytes());
    f.extend((RATE as u32).to_le_bytes()); f.extend((2 * RATE as u32).to_le_bytes()); f.extend(2u16.to_le_bytes()); f.extend(16u16.to_le_bytes()); f.extend(b"data"); f.extend(size.to_le_bytes());
    let (all, ramp) = (tone.len() * symbol, RATE / 50);
    for i in 0..WINDOW {
        let v = match i.checked_sub(RATE).filter(|i| *i < all) {                    // it starts at second 1
            Some(i) => {
                phase = (phase + (hz + (tone[i / symbol] as f64 - 1.5) * RATE as f64 / symbol as f64) / RATE as f64).fract();
                let edge = (i.min(all - 1 - i) as f64 / ramp as f64).min(1.0);       // 20 ms up and down, without a click
                (phase * std::f64::consts::TAU).sin() * edge * 26000.0
            }
            None => 0.0,
        };
        f.extend((v.round() as i16).to_le_bytes());
    }
    std::fs::write(path, f).map_err(|e| format!("{path}: {e}"))
}

fn run() -> Result<(), String> {
    let mut s = Station { cfg: Config::default(), heard: Heard::default(), calls: Calls::default(), json: false, memory: true };
    let (mut files, mut start, mut out, mut hz) = (vec![], None, None, 1500.0);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--json" => s.json = true,
            "--no-memory" => s.memory = false,
            "--start" => start = Some(value()?.parse().map_err(|_| "--start needs a Unix time")?),
            "--width" => s.cfg.width = value()?.parse().ok().filter(|w| (10..=1_000_000).contains(w)).ok_or("--width needs a number from 10 up")?,
            "--tones" => {
                let m = message(&value()?)?;
                println!("{}", tones(m).map(|t| t.to_string()).join(" "));
                return Ok(());
            }
            "--send" => { let path = value()?; out = Some((path, message(&value()?)?)) }
            "--at" => hz = value()?.parse().ok().filter(|h| (1400.0..=1600.0).contains(h)).ok_or("--at needs a frequency from 1400 to 1600")?,
            "-" => files.push(a),
            _ if a.starts_with('-') => return Err(format!("unknown option {a}")),
            _ => files.push(a),
        }
    }
    if let Some((path, m)) = out { return send(&path, m, hz) }
    if files.is_empty() { return Err(USAGE.into()) }
    if files == ["-"] { return live(s, start) }
    for f in &files { let x = wav(f)?; s.window(&x, None, f.rsplit('/').next().unwrap_or(f)) }
    Ok(())
}

fn main() { if let Err(e) = run() { eprintln!("{e}"); exit(2) } }
