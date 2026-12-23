//! Two minutes of audio in, messages out.
//!
//! 1. Take the 375 Hz around 1500 Hz out of the audio.
//! 2. Search all start times, frequencies and drifts for the known sync bits.
//! 3. For each place that looks promising: refine it, turn the tones into likelihoods over 1 to 6 symbols at a time, find the best messages.
//! 4. Work out how probable it is that the message is right, and accept only good odds.
//! 5. Subtract what was decoded and look again.
use crate::{fec, protocol::{interleave, sync, tones, Message, SYMBOLS}};
use rustfft::{num_complex::Complex32 as C, num_traits::Zero, FftPlanner};
use std::{collections::HashMap, f32::consts::PI, sync::atomic::{AtomicUsize, Ordering}, sync::Mutex};

pub const RATE: usize = 12000;          // of the audio
const SECONDS: usize = 120;
const DOWN: usize = 32;                 // to 375 samples a second
const FS: f32 = (RATE / DOWN) as f32;
const LEN: usize = 256;                 // one symbol
const TONE: f32 = FS / LEN as f32;      // 1.4648 Hz
const CENTER: usize = 1500;
const PAD: usize = 768;                 // silence put in front, for signals that start early
const TOTAL: usize = PAD + SECONDS * RATE / DOWN;
const HOP: usize = 64;                  // time step of the search
const FINE: usize = 4;                  // frequency steps per tone in the search

#[derive(Clone, Debug)]
pub struct Config {
    /// How many signals to try in each pass.
    pub candidates: usize,
    /// How often to look again after subtracting.
    pub passes: usize,
    /// Beginnings of messages kept by the decoder.
    pub width: usize,
    pub threads: usize,
    /// Hz to each side of 1500 Hz that are searched.
    pub reach: f32,
    /// Accept a message when it is this many times (as a power of 2) more likely right than wrong.
    pub sure: f32,
}
impl Default for Config {
    fn default() -> Self {
        Config { candidates: 120, passes: 3, width: 1500, threads: std::thread::available_parallelism().map_or(1, |n| n.get()), reach: 110.0, sure: 12.0 }
    }
}

#[derive(Clone, Debug)]
pub struct Spot {
    pub message: Message,
    pub bits: u64,
    /// In 2500 Hz, as usual for WSPR.
    pub snr_db: f32,
    /// Seconds later than one second after the even minute.
    pub dt: f32,
    /// Audio frequency in the middle of the signal, at half time.
    pub freq_hz: f32,
    pub drift_hz_min: f32,
    /// Doppler spread of the path in Hz: the one that fits best of 0, 0.2, 0.5, 1.2 and 3.
    pub spread_hz: f32,
    /// Power of 2 of the odds that the message is right.
    pub odds: f32,
}

/// Messages heard lately. A message that was heard before needs less evidence than one out of the blue.
#[derive(Default, Clone)]
pub struct Heard(HashMap<u64, f64>);
impl Heard {
    pub fn add(&mut self, bits: u64, unix: f64) { self.0.insert(bits, unix); }
    pub fn forget_before(&mut self, unix: f64) { self.0.retain(|_, t| *t >= unix) }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
}

#[derive(Clone, Copy, Debug)]
struct Place { start: f32, freq: f32, drift: f32 }      // sample of the first symbol; Hz from the center at half time; Hz per second
type Table = [[C; 4]; SYMBOLS];
const PARTS: usize = 4;                 // a symbol is cut into so many pieces, to follow a signal that changes within it
type Pieces = [[[C; PARTS]; 4]; SYMBOLS];

/// ln(I0(x)), for the size of a sum of signal and noise with unknown phase.
fn ln_i0(x: f32) -> f32 {
    if x < 3.75 { let t = (x / 3.75).powi(2); (1.0 + t * (3.5156229 + t * (3.0899424 + t * (1.2067492 + t * (0.2659732 + t * (0.0360768 + t * 0.0045813)))))).ln() }
    else { let t = 3.75 / x; x - 0.5 * x.ln() + (0.39894228 + t * (0.01328592 + t * (0.00225319 + t * (-0.00157565 + t * (0.00916281 + t * (-0.02057706 + t * (0.02635537 + t * (-0.01647633 + t * 0.00392377)))))))).ln() }
}
/// ln(e^a + e^b)
fn add(a: f32, b: f32) -> f32 { a.max(b) + (-(a - b).abs()).exp().ln_1p() }
/// Value below which the given part of the list lies.
fn part(v: &mut [f32], p: f32) -> f32 { let k = ((v.len() - 1) as f32 * p) as usize; *v.select_nth_unstable_by(k, f32::total_cmp).1 }

struct Window { z: Vec<C>, by_time: Vec<f32>, by_freq: Vec<f32> }

/// The noise the receiver works against: by time (one value per symbol length) and by frequency (one per tone spacing).
fn noise(z: &[C], planner: &mut FftPlanner<f32>) -> (Vec<f32>, Vec<f32>) {
    let fft = planner.plan_fft_forward(LEN);
    let (blocks, half) = ((TOTAL - PAD) / LEN, 100isize);       // up to 146 Hz from the center: inside the filter
    let mut p = vec![vec![0f32; 2 * half as usize + 1]; blocks];
    for (b, row) in p.iter_mut().enumerate() {
        // a soft window, or loud signals would raise the noise everywhere
        let mut x: Vec<C> = z[PAD + b * LEN..][..LEN].iter().enumerate().map(|(i, v)| v * (1.0 - (2.0 * PI * (i as f32 + 0.5) / LEN as f32).cos()) * (2.0f32 / 3.0).sqrt()).collect();
        fft.process(&mut x);
        for (k, v) in row.iter_mut().enumerate() { *v = x[(k as isize - half).rem_euclid(LEN as isize) as usize].norm_sqr() / LEN as f32 }
    }
    let live: Vec<usize> = (0..blocks).filter(|&b| p[b].iter().sum::<f32>() > 0.0).collect();
    let (mut by_time, mut by_freq) = (vec![1f32; blocks], vec![]);
    for _ in 0..3 {
        let mean: Vec<f32> = (0..p[0].len()).map(|k| live.iter().map(|&b| p[b][k] / by_time[b]).sum::<f32>() / live.len().max(1) as f32).collect();
        // signals only add, so the noise is what the quieter tones show. An average of many noise powers varies little: 2 to 3% low at this point
        let floor = |lo: usize, hi: usize| -> Vec<f32> { (0..mean.len()).map(|k| { let k = k.clamp(lo, hi - 1); (part(&mut mean[k.saturating_sub(30).max(lo)..(k + 31).min(hi)].to_vec(), 0.35) * 1.025).max(1e-12) }).collect() };
        by_freq = floor(0, mean.len());
        // A narrow filter in the receiver leaves nothing at the sides. That is not quiet noise, so only what the filter lets through counts
        let least = by_freq.iter().copied().fold(0.0, f32::max) / 100.0;
        let open = |k: &usize| mean[*k..*k + 5].iter().all(|v| *v > least);
        let (lo, hi) = ((0..mean.len() - 4).find(open).unwrap_or(0), (0..mean.len() - 4).rev().find(open).map_or(mean.len(), |k| k + 5));
        if hi - lo < mean.len() { by_freq = floor(lo, hi) }
        // The noise goes up with static, and down when the receiver's gain control reacts to something strong. Only tones without a signal
        // tell. Single powers are spread exponentially, 35% of them lie below 0.431 times the mean
        let mut free: Vec<usize> = (lo..hi).filter(|&k| mean[k] < 1.35 * by_freq[k]).collect();
        if free.len() < 20 { free = (lo..hi).collect() }
        by_time = p.iter().map(|row| { let mut r: Vec<f32> = free.iter().map(|&k| row[k] / by_freq[k]).collect(); let g = part(&mut r, 0.35) / 0.431; if g > 1.3 || (0.01..0.77).contains(&g) { g } else { 1.0 } }).collect();
    }
    (by_time, by_freq)
}
impl Window {
    fn new(z: Vec<C>, planner: &mut FftPlanner<f32>) -> Self { let (by_time, by_freq) = noise(&z, planner); Window { z, by_time, by_freq } }
    fn floor(&self, freq: f32) -> f32 { let k = (freq / TONE).round() as isize + (self.by_freq.len() / 2) as isize; self.by_freq[k.clamp(0, self.by_freq.len() as isize - 1) as usize] }
    fn gain(&self, sample: f32) -> f32 { let b = ((sample - PAD as f32) / LEN as f32) as isize; self.by_time[b.clamp(0, self.by_time.len() as isize - 1) as usize] }

    /// How strongly each tone is there in each symbol, scaled so that noise alone has a mean power of 1.
    fn table(&self, p: Place) -> Table { self.pieces(p).map(|r| r.map(|v| v.iter().sum())) }
    /// The same, with every symbol in pieces.
    fn pieces(&self, p: Place) -> Pieces {
        let mut t = [[[C::zero(); PARTS]; 4]; SYMBOLS];
        let start = p.start.round() as isize;
        let half = (SYMBOLS * LEN) as f32 / 2.0;
        let scale = 1.0 / (LEN as f32 * self.floor(p.freq)).sqrt();
        for (k, row) in t.iter_mut().enumerate() {
            let at = start + (k * LEN) as isize;
            if at < 0 || at as usize + LEN > self.z.len() { continue }
            // the drift inside one symbol is ignored; the phase between symbols is kept right
            let mid = ((k * LEN + LEN / 2) as f32 - half) / FS;
            let f = p.freq + p.drift * mid;
            let phase = p.freq * mid + p.drift * mid * mid / 2.0;
            let x = &self.z[at as usize..][..LEN];
            for (tone, v) in row.iter_mut().enumerate() {
                let hz = f + (tone as f32 - 1.5) * TONE;
                // tone number times spacing makes whole turns per symbol, except for the half tone that is taken out here
                let first = -2.0 * PI * ((phase - 1.5 * TONE * mid).fract() + (tone as f32) * 0.5 - hz * (LEN as f32 / 2.0) / FS);
                let (mut w, step) = (C::from_polar(1.0, first), C::from_polar(1.0, -2.0 * PI * hz / FS));
                for (v, x) in v.iter_mut().zip(x.chunks(LEN / PARTS)) { let mut s = C::zero(); for x in x { s += x * w; w *= step } *v = s * scale }
            }
            let g = self.gain(at as f32 + LEN as f32 / 2.0);
            if g != 1.0 { let g = 1.0 / g.sqrt(); for v in row.iter_mut().flatten() { *v *= g } }
        }
        t
    }
}

/// Moves a table by a little frequency and drift, without going back to the samples.
fn turn(t: &Table, df: f32, dd: f32) -> Table {
    let mut o = *t;
    for (k, row) in o.iter_mut().enumerate() {
        let s = (k as f32 + 0.5 - SYMBOLS as f32 / 2.0) * LEN as f32 / FS;
        let w = C::from_polar(1.0, -2.0 * PI * (df * s + dd * s * s / 2.0));
        for v in row { *v *= w }
    }
    o
}

/// The amplitude of the signal in each symbol. It follows fading, but never falls to nothing.
fn amplitude(t: &Table) -> [f32; SYMBOLS] {
    let e: Vec<f32> = t.iter().enumerate().map(|(k, r)| r[sync(k)].norm_sqr() + r[sync(k) + 2].norm_sqr() - 2.0).collect();
    let all = (e.iter().sum::<f32>() / SYMBOLS as f32).max(0.5);
    std::array::from_fn(|k| {
        let (mut s, mut n) = (0.0, 0.0);
        for (j, e) in e.iter().enumerate() { let d = (j as f32 - k as f32) / 14.0; if d.abs() < 1.0 { let w = (PI * d / 2.0).cos().powi(2); s += w * e; n += w } }
        (0.35 * all.min(3.0) + s / n * if all < 3.0 { 0.65 } else { 1.0 }).max(0.25 * all.min(3.0)).sqrt()
    })
}
/// The amplitude, and the table made ready for it. A fading signal is never cleaner than about 15 dB: it smears into its own other tones.
fn settle(mut t: Table, x: &mut Pieces) -> (Table, [f32; SYMBOLS]) {
    let mut a = amplitude(&t);
    for ((a, r), x) in a.iter_mut().zip(&mut t).zip(x) { let g = (1.0 + 0.03 * *a * *a).sqrt(); *a /= g; for v in r { *v /= g } for v in x.iter_mut().flatten() { *v /= g } }
    (t, a)
}

/// Two of the four tones are empty in every symbol, and the sync pattern says which. What is there is noise, or a neighbor on the same
/// frequency. Where it is more than the noise, everything is made smaller, or the decoder would trust the neighbor's tones.
fn quiet(t: &Table, x: &mut Pieces) {
    let q: Vec<f32> = t.iter().enumerate().map(|(k, r)| (r[1 - sync(k)].norm_sqr() + r[3 - sync(k)].norm_sqr()) / 2.0).collect();
    for (k, row) in x.iter_mut().enumerate() {
        let near = &q[k.saturating_sub(30)..(k + 31).min(SYMBOLS)];
        let m = near.iter().sum::<f32>() / near.len() as f32;
        if m > 1.0 + 1.5 / (near.len() as f32 * 2.0).sqrt() { let g = m.sqrt().recip(); for v in row.iter_mut().flatten() { *v *= g } }     // more than chance
    }
}

/// Goes through the symbols in groups of n. For each group: ln of the likelihood of every combination of data bits.
fn groups(t: &Table, a: &[f32; SYMBOLS], n: usize, mut each: impl FnMut(usize, &[f32])) {
    let mut like = [0f32; 64];
    let mut k = 0;
    while k < SYMBOLS {
        let m = n.min(SYMBOLS - k);
        let amp = a[k..k + m].iter().sum::<f32>() / m as f32;
        for (d, l) in like[..1 << m].iter_mut().enumerate() {
            let s: C = (0..m).map(|i| t[k + i][sync(k + i) + 2 * (d >> i & 1)]).sum();
            *l = ln_i0(2.0 * amp * s.norm());
        }
        each(k, &like[..1 << m]);
        k += m;
    }
}

/// The best receiver for a signal that comes over many paths and changes at random: which patterns of change over a group of symbols
/// are likely (as weights for the pieces), and how strong each is on average.
struct Fading { n: usize, patterns: Vec<(f32, Vec<f32>)> }
impl Fading {
    /// For groups of n symbols and a Doppler spread in Hz.
    fn new(n: usize, spread: f32) -> Self {
        let m = n * PARTS;
        let piece = LEN as f32 / PARTS as f32 / FS;
        let mut a: Vec<Vec<f32>> = (0..m).map(|i| (0..m).map(|j| (-0.5 * (PI * spread * (i as f32 - j as f32) * piece).powi(2)).exp()).collect()).collect();
        let mut v: Vec<Vec<f32>> = (0..m).map(|i| (0..m).map(|j| (i == j) as u8 as f32).collect()).collect();
        // Jacobi's method for eigenvectors: turn pairs of axes until nothing is left beside the diagonal
        for _ in 0..12 { for p in 0..m { for q in p + 1..m {
            if a[p][q].abs() < 1e-9 { continue }
            let angle = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
            let (s, c) = angle.sin_cos();
            for row in a.iter_mut().chain(v.iter_mut()) { let (x, y) = (row[p], row[q]); row[p] = c * x - s * y; row[q] = s * x + c * y }
            for k in 0..m { let (x, y) = (a[p][k], a[q][k]); a[p][k] = c * x - s * y; a[q][k] = s * x + c * y }
        } } }
        let mut patterns: Vec<_> = (0..m).map(|k| (a[k][k], v.iter().map(|r| r[k]).collect())).collect();
        patterns.sort_by(|a: &(f32, Vec<f32>), b| b.0.total_cmp(&a.0));
        patterns.retain(|p| p.0 > 0.02 * m as f32);
        Fading { n, patterns }
    }
    fn groups(&self, t: &Pieces, a: &[f32; SYMBOLS], mut each: impl FnMut(usize, &[f32])) {
        let mut like = [0f32; 64];
        let mut k = 0;
        while k < SYMBOLS {
            let m = self.n.min(SYMBOLS - k);
            let power = a[k..k + m].iter().map(|a| a * a).sum::<f32>() / m as f32;
            like[..1 << m].fill(0.0);
            for (size, pattern) in &self.patterns {
                let own: [[C; 2]; 6] = std::array::from_fn(|i| std::array::from_fn(|b| if i < m { t[k + i][sync(k + i) + 2 * b].iter().zip(&pattern[i * PARTS..]).map(|(v, p)| v * p).sum() } else { C::zero() }));
                let s = power * size / PARTS as f32;                     // against noise of 1
                for (d, l) in like[..1 << m].iter_mut().enumerate() { *l += (0..m).map(|i| own[i][d >> i & 1]).sum::<C>().norm_sqr() * PARTS as f32 * s / (1.0 + s) - s.ln_1p() }
            }
            each(k, &like[..1 << m]);
            k += m;
        }
    }
}
/// The ways to weigh the received tones: a steady signal, or a fading one.
enum Way { Steady(usize), Fading(Fading) }
impl Way {
    fn n(&self) -> usize { match self { Way::Steady(n) => *n, Way::Fading(f) => f.n } }
    fn groups(&self, t: &Table, x: &Pieces, a: &[f32; SYMBOLS], each: impl FnMut(usize, &[f32])) { match self { Way::Steady(n) => groups(t, a, *n, each), Way::Fading(f) => f.groups(x, a, each) } }
}

/// How much of its power a signal keeps within one tone when the path spreads it by so many Hz.
fn kept(spread: f32) -> f32 {
    let piece = (LEN / PARTS) as f32 / FS;
    (0..PARTS * PARTS).map(|i| (-0.5 * (PI * spread * ((i / PARTS) as f32 - (i % PARTS) as f32) * piece).powi(2)).exp()).sum::<f32>() / (PARTS * PARTS) as f32
}

/// How well the sync bits fit, whatever the data.
fn fit(t: &Table, a: f32, n: usize) -> f32 {
    let mut s = 0.0;
    groups(t, &[a; SYMBOLS], n, |_, l| { let m = l.iter().copied().fold(f32::MIN, f32::max); s += m + l.iter().map(|v| (v - m).exp()).sum::<f32>().ln() });
    s
}

/// Coded bits as ln(P(0)/P(1)), in the order of the encoder.
fn likelihoods(way: &Way, t: &Table, x: &Pieces, a: &[f32; SYMBOLS], at: &[usize; SYMBOLS]) -> [f32; SYMBOLS] {
    let mut by_symbol = [0f32; SYMBOLS];
    way.groups(t, x, a, |k, l| for i in 0..l.len().trailing_zeros() as usize {
        let (mut zero, mut one) = (f32::MIN, f32::MIN);
        for (d, &v) in l.iter().enumerate() { let s = if d >> i & 1 == 0 { &mut zero } else { &mut one }; *s = add(*s, v) }
        by_symbol[k + i] = zero - one;
    });
    std::array::from_fn(|i| by_symbol[at[i]])
}

/// Evidence for every combination of data bits in each group, in bits: how much more likely it makes what was received than random data
/// does. Added up for a whole message, a wrong one reaches x by chance only once in 2^x, so the sum can be weighed directly against
/// the number of messages there are.
fn evidence(way: &Way, t: &Table, x: &Pieces, a: &[f32; SYMBOLS]) -> Vec<f32> {
    let mut out = Vec::with_capacity((SYMBOLS / way.n() + 1) << way.n());
    way.groups(t, x, a, |_, l| {
        let mean = l.iter().copied().fold(f32::MIN, add) - (l.len() as f32).ln();
        out.extend(l.iter().map(|v| (v - mean) / 2f32.ln()));
    });
    out
}
fn sum(evidence: &[f32], n: usize, tone: &[u8; SYMBOLS]) -> f32 {
    let (mut e, mut at) = (0.0, 0);
    for g in tone.chunks(n) { e += evidence[at + g.iter().enumerate().fold(0, |d, (i, t)| d | (*t as usize >> 1) << i)]; at += 1 << g.len() }
    e
}

/// Power of 2 of the chance that a station sends just this message, before listening.
fn prior(m: &Message) -> f32 { match m { Message::Plain { .. } => -46.5, _ => -51.0 } }        // all legal ones alike; the other kinds are rarer
/// A message heard before.
struct Known { bits: u64, tone: [u8; SYMBOLS], message: Message }

struct Found { bits: u64, message: Message, place: Place, odds: f32, power: f32, spread: f32 }

/// What is tried at each place: Doppler spread in Hz, 0 for a steady signal, and the number of symbols judged together.
const WAYS: [(f32, usize); 6] = [(0.0, 2), (0.0, 6), (0.2, 6), (0.5, 4), (1.2, 3), (3.0, 2)];
/// Picking the best of several tries flatters a wrong message by about this much (examples/calibrate.rs shows it).
const TRIES: f32 = 2.5;

/// Mean power in the two tones of each symbol that sync says are empty. Noise alone gives 1, more means neighbors on the same frequency.
fn empty(t: &Table) -> f32 { t.iter().enumerate().map(|(k, r)| r[1 - sync(k)].norm_sqr() + r[3 - sync(k)].norm_sqr()).sum::<f32>() / (2 * SYMBOLS) as f32 }

/// Extra evidence asked for in a crowd, in bits, because so many more places are tried there.
const CROWD: f32 = 3.0;

fn try_place(w: &Window, p: Place, cfg: &Config, known: &[Known], ways: &[Way], at: &[usize; SYMBOLS]) -> Option<Found> {
    let found = try_from(w, p, cfg, known, ways, at, false);
    if found.is_some() || empty(&w.table(p)) < 1.6 { return found }
    // Stations with good clocks start together, so their sync patterns line up. If they are on the same frequency as well, the sync bits
    // lead to a place somewhere between them. Then only trying shows where each one is.
    let cfg = Config { sure: cfg.sure + CROWD, ..cfg.clone() };
    let near = (-2..=2).flat_map(|s| (-2..=2).map(move |f| Place { start: p.start + 24.0 * s as f32, freq: p.freq + 0.3 * f as f32, ..p }));
    near.filter_map(|p| try_from(w, p, &cfg, known, ways, at, true)).max_by(|a, b| a.odds.total_cmp(&b.odds))
}

fn try_from(w: &Window, mut p: Place, cfg: &Config, known: &[Known], ways: &[Way], at: &[usize; SYMBOLS], crowd: bool) -> Option<Found> {
    // start time, then frequency and drift, first roughly and then with the phase of several symbols together
    let a = 1.2;
    let best = |list: &mut dyn Iterator<Item = (f32, Place, Option<Table>)>| list.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    for (span, step, n) in [(32, 16, 1), (12, 6, 2)].into_iter().skip(crowd as usize) {
        p = best(&mut (-span..=span).step_by(step).map(|d| { let q = Place { start: p.start + d as f32, ..p }; (fit(&w.table(q), a, n), q, None) })).1;
        let t = w.table(p);
        let (reach, by, slope) = if n == 1 { (0.36, 0.06, 0.012) } else { (0.08, 0.02, 0.004) };
        let c = (reach / by) as i32;
        p = best(&mut (-c..=c).flat_map(|i| (-2..=2).map(move |j| (i as f32 * by, j as f32 * slope))).map(|(df, dd)| (fit(&turn(&t, df, dd), a, n + 1), Place { freq: p.freq + df, drift: p.drift + dd, ..p }, None))).1;
    }
    let mut x = w.pieces(p);
    let raw: Table = x.map(|r| r.map(|v| v.iter().sum()));
    quiet(&raw, &mut x);
    let t: Table = x.map(|r| r.map(|v| v.iter().sum()));
    let (t, amp) = settle(t, &mut x);
    let mut top: Option<Found> = None;
    let mut offer = |bits: u64, message: Message, tone: &[u8; SYMBOLS], odds: f32| if top.as_ref().is_none_or(|f| odds > f.odds) {
        let power = raw.iter().zip(tone).map(|(r, &k)| r[k as usize].norm_sqr()).sum::<f32>() / SYMBOLS as f32 - 1.0;
        top = Some(Found { bits, message, place: p, odds, power, spread: 0.0 });
        return odds > 40.0
    } else { false };
    for way in ways {
        let (llr, ev, n) = (likelihoods(way, &t, &x, &amp, at), evidence(way, &t, &x, &amp), way.n());
        let mut done = false;
        for k in known {
            let odds = sum(&ev, n, &k.tone) - (known.len() as f32).log2() - 1.0 - TRIES;
            if odds < cfg.sure { continue }
            // The station may have changed its locator or power. The bits after the callsign, and those after the locator, must speak for the old ones too
            let coded: Vec<f32> = (0..SYMBOLS).map(|i| { let l = if k.tone[at[i]] & 2 == 0 { llr[i] } else { -llr[i] }; 1.0 - (-l).exp().ln_1p() / 2f32.ln() }).collect();
            let odds = odds.min(coded[56..].iter().sum::<f32>() - 1.0).min(coded[86..].iter().sum::<f32>() + 3.0);
            done |= offer(k.bits, k.message.clone(), &k.tone, odds);
        }
        for bits in fec::decode(&llr, cfg.width, 4) {
            // What a strong neighbor leaves behind can fit a callsign of only zeros, 000AAA. Others that start with digits are real: balloons send them as telemetry
            if bits >> 22 == 0 { continue }
            let Some(message) = Message::unpack(bits) else { continue };
            let tone = tones(bits);
            let odds = sum(&ev, n, &tone) + prior(&message) - TRIES;
            done |= offer(bits, message, &tone, odds);
        }
        if done { break }                       // beyond doubt, no need to go on
    }
    let mut top = top.filter(|f| f.odds >= cfg.sure)?;
    let tone = tones(top.bits);
    let how = ways.iter().map(|way| sum(&evidence(way, &t, &x, &amp), way.n(), &tone)).enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    top.spread = WAYS[how].0;
    Some(top)
}

/// The places where the sync bits fit best, the best first.
fn search(w: &Window, cfg: &Config, planner: &mut FftPlanner<f32>) -> Vec<Place> {
    let size = LEN * FINE;
    let fft = planner.plan_fft_forward(size);
    let frames = (TOTAL - LEN) / HOP + 1;
    let reach = (cfg.reach / TONE * FINE as f32) as isize;
    let edge = reach + 8 * FINE as isize;                       // room for drift and for the four tones
    let width = (2 * edge + 1) as usize;
    // for each time and lowest tone: ln of the likelihood of sync bit 1 against 0
    let mut d = vec![0f32; frames * width];
    let mut x = vec![C::zero(); size];
    let mut like = vec![0f32; width + 3 * FINE];
    for t in 0..frames {
        x.fill(C::zero());
        x[..LEN].copy_from_slice(&w.z[t * HOP..][..LEN]);
        fft.process(&mut x);
        let g = 1.0 / w.gain((t * HOP + LEN / 2) as f32) / LEN as f32;
        for (k, l) in like.iter_mut().enumerate() {
            let k = k as isize - edge;
            *l = ln_i0(2.4 * (x[k.rem_euclid(size as isize) as usize].norm_sqr() * g / w.floor(k as f32 * TONE / FINE as f32)).sqrt());
        }
        for k in 0..width { d[t * width + k] = add(like[k + FINE], like[k + 3 * FINE]) - add(like[k], like[k + 2 * FINE]) }
    }
    let starts = (frames - (SYMBOLS - 1) * LEN / HOP).min((PAD + (9.0 * FS) as usize) / HOP);     // 8 seconds late at most
    let signs: Vec<f32> = (0..SYMBOLS).map(|k| 2.0 * sync(k) as f32 - 1.0).collect();
    let drifts = -20..=20;                                      // half steps between the middle and the end: 4 Hz a minute at most
    let shifts: Vec<Vec<isize>> = drifts.clone().map(|q| (0..SYMBOLS).map(|k| (q as f32 / 2.0 * (k as f32 - 80.5) / 80.5).round() as isize).collect()).collect();
    let mut best = Vec::new();
    for f in -reach..=reach {
        let mut top = (f32::MIN, 0, 0);
        let k0 = f + edge - (1.5 * FINE as f32) as isize;       // f is the middle of the four tones
        for (q, shift) in shifts.iter().enumerate() {
            for s in 0..starts {
                let v: f32 = (0..SYMBOLS).map(|k| signs[k] * d[(s + k * LEN / HOP) * width + (k0 + shift[k]) as usize]).sum();
                if v > top.0 { top = (v, s, q) }
            }
        }
        let drift = (top.2 as f32 - 20.0) / 2.0 * TONE / FINE as f32 / (80.5 * LEN as f32 / FS);
        best.push((top.0, Place { start: (top.1 * HOP) as f32, freq: f as f32 * TONE / FINE as f32, drift }));
    }
    let mut out: Vec<_> = (0..best.len()).filter(|&i| (1..=2).all(|j| (i < j || best[i - j].0 <= best[i].0) && best.get(i + j).is_none_or(|b| b.0 < best[i].0))).map(|i| best[i]).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.truncate(cfg.candidates);
    out.into_iter().map(|b| b.1).collect()
}

/// Takes a decoded signal out, following its amplitude and phase as they changed on the way.
fn subtract(z: &mut [C], f: &Found) {
    let (tone, start, n) = (tones(f.bits), f.place.start.round() as isize, SYMBOLS * LEN);
    let mut phase = 0f64;
    let model: Vec<C> = (0..n).map(|i| {
        let hz = f.place.freq + f.place.drift * ((i as f32 + 0.5 - n as f32 / 2.0) / FS) + (tone[i / LEN] as f32 - 1.5) * TONE;
        let c = C::from_polar(1.0, (phase % 1.0) as f32 * 2.0 * PI);
        phase += (hz / FS) as f64;
        c
    }).collect();
    let get = |z: &[C], i: usize| usize::try_from(start + i as isize).ok().and_then(|j| z.get(j)).copied().unwrap_or_default();
    // running mean, twice, over about two symbols: smooth enough to leave the noise, quick enough for fading
    let mut a: Vec<C> = (0..n).map(|i| get(z, i) * model[i].conj()).collect();
    for _ in 0..2 {
        let half = 220;
        let mut sum = vec![C::zero(); n + 1];
        for i in 0..n { sum[i + 1] = sum[i] + a[i] }
        a = (0..n).map(|i| { let (l, r) = (i.saturating_sub(half), (i + half + 1).min(n)); (sum[r] - sum[l]) / (r - l) as f32 }).collect();
    }
    for i in 0..n { if let Some(v) = usize::try_from(start + i as isize).ok().and_then(|j| z.get_mut(j)) { *v -= a[i] * model[i] } }
}

/// The band around 1500 Hz as a slow complex signal.
fn baseband(audio: &[f32], planner: &mut FftPlanner<f32>) -> Vec<C> {
    let (n, m) = (SECONDS * RATE, SECONDS * RATE / DOWN);
    let mut x: Vec<C> = audio.iter().take(n).map(|&v| C::new(v, 0.0)).collect();
    x.resize(n, C::zero());
    planner.plan_fft_forward(n).process(&mut x);
    let mut y: Vec<C> = (0..m).map(|k| x[CENTER * SECONDS + k - if k < m / 2 { 0 } else { m }] / n as f32).collect();
    planner.plan_fft_inverse(m).process(&mut y);
    let mut z = vec![C::zero(); PAD];
    z.extend(y);
    z
}

/// `audio` is 12000 samples a second and starts at an even minute. The strongest message comes first.
pub fn decode(audio: &[f32], cfg: &Config, heard: &Heard) -> Vec<Spot> {
    let mut planner = FftPlanner::new();
    let at = interleave();
    let mut w = Window::new(baseband(audio, &mut planner), &mut planner);
    if w.z.iter().all(|v| v.norm_sqr() == 0.0) { return vec![] }
    let known: Vec<Known> = heard.0.keys().filter_map(|&bits| Some(Known { bits, tone: tones(bits), message: Message::unpack(bits)? })).collect();
    let ways: Vec<Way> = WAYS.iter().map(|&(spread, n)| if spread == 0.0 { Way::Steady(n) } else { Way::Fading(Fading::new(n, spread)) }).collect();
    let mut all: Vec<Spot> = Vec::new();
    for _ in 0..cfg.passes {
        let places = search(&w, cfg, &mut planner);
        let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::<Found>::new()));
        std::thread::scope(|s| for _ in 0..cfg.threads.max(1) {
            s.spawn(|| while let Some(&p) = places.get(next.fetch_add(1, Ordering::Relaxed)) {
                if let Some(f) = try_place(&w, p, cfg, &known, &ways, &at) { found.lock().unwrap().push(f) }
            });
        });
        let mut found = found.into_inner().unwrap();
        found.sort_by(|a, b| b.power.total_cmp(&a.power));
        let before = all.len();
        for f in found {
            if all.iter().any(|s| s.bits == f.bits) { continue }
            let power = f.power.max(0.05) * w.floor(f.place.freq) / kept(f.spread);
            subtract(&mut w.z, &f);
            all.push(Spot {
                bits: f.bits, snr_db: power, dt: (f.place.start - PAD as f32) / FS - 1.0,
                freq_hz: CENTER as f32 + f.place.freq, drift_hz_min: f.place.drift * 60.0, spread_hz: f.spread, odds: f.odds, message: f.message,
            });
        }
        if all.len() == before { break }
        let z = std::mem::take(&mut w.z);
        w = Window::new(z, &mut planner);
    }
    // only now that all signals are out, the noise can be measured well
    for s in &mut all { s.snr_db = 10.0 * (s.snr_db / w.floor(s.freq_hz - CENTER as f32) / (LEN as f32 / FS * 2500.0)).log10() }
    all.sort_by(|a, b| b.snr_db.total_cmp(&a.snr_db));
    all
}
