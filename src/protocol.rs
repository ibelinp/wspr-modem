//! WSPR messages: text to 50 bits to 162 tones, and back.
//!
//! Written from published descriptions only: "The WSPR Coding Process" by Andy Talbot G4JNT, and appendix B of the
//! "WSPR 2.0 User's Guide" by Joe Taylor K1JT, which also has the worked example used in the tests below.
use std::{collections::HashMap, fmt};

pub const SYMBOLS: usize = 162;
/// The last bits sent are 31 zeros that empty the encoder.
pub const STEPS: usize = 81;
pub const POLY: [u32; 2] = [0xF2D05351, 0xE4613C47];

const SYNC_TEXT: &[u8; SYMBOLS] = b"110000001000111000100101111000000010010100000010110011010001101000011010101010010010110001101010001000001001001110110011010001110000010100110000000110101100011000";
/// The sync bit of symbol `k`, the lower bit of its tone.
pub const fn sync(k: usize) -> usize { (SYNC_TEXT[k] - b'0') as usize }

/// Where coded bit `i` goes: the order of 8-bit numbers read backwards, leaving out those that do not fit.
pub fn interleave() -> [usize; SYMBOLS] {
    let mut at = [0; SYMBOLS];
    for (i, j) in (0..=255u8).map(|v| v.reverse_bits() as usize).filter(|&j| j < SYMBOLS).enumerate() { at[i] = j }
    at
}

/// The 162 coded bits in the order the encoder makes them.
pub fn convolve(message: u64) -> [u8; SYMBOLS] {
    let (mut out, mut reg) = ([0; SYMBOLS], 0u32);
    for i in 0..STEPS {
        reg = reg << 1 | if i < 50 { (message >> (49 - i) & 1) as u32 } else { 0 };
        for (j, p) in POLY.iter().enumerate() { out[2 * i + j] = ((reg & p).count_ones() & 1) as u8 }
    }
    out
}

/// 50 bits to tones 0 to 3.
pub fn tones(message: u64) -> [u8; SYMBOLS] {
    let (bits, at) = (convolve(message), interleave());
    let mut t = [0; SYMBOLS];
    for (i, &b) in bits.iter().enumerate() { t[at[i]] = 2 * b + sync(at[i]) as u8 }
    t
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Message {
    /// Callsign, 4-character locator, dBm.
    Plain { call: String, grid: String, dbm: u8 },
    /// Callsign with a prefix or suffix, dBm. No room for the locator.
    Compound { call: String, dbm: u8 },
    /// A 15-bit hash instead of the callsign, 6-character locator, dBm.
    Hashed { hash: u16, grid: String, dbm: u8 },
}
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Message::Plain { call, grid, dbm } => write!(f, "{call} {grid} {dbm}"),
            Message::Compound { call, dbm } => write!(f, "{call} {dbm}"),
            Message::Hashed { grid, dbm, .. } => write!(f, "<...> {grid} {dbm}"),
        }
    }
}

const CALLS: u32 = 262_177_560;         // 37 * 36 * 10 * 27 * 27 * 27
const GRIDS: u32 = 32_400;              // 180 * 180
const SUFFIXES: u32 = 60_000;           // add-on numbers from here up are suffixes
fn power_ok(dbm: i32) -> bool { (0..=60).contains(&dbm) && matches!(dbm % 10, 0 | 3 | 7) }
fn digit(c: u8) -> Option<u32> { match c { b'0'..=b'9' => Some((c - b'0') as u32), b'A'..=b'Z' => Some((c - b'A') as u32 + 10), b' ' => Some(36), _ => None } }
fn letter(v: u32) -> char { match v { 0..=9 => (b'0' + v as u8) as char, 10..=35 => (b'A' + v as u8 - 10) as char, _ => ' ' } }

/// Six places: letter, digit or space; letter or digit; digit; then three times letter or space.
fn pack_six(c: &[u8; 6]) -> Option<u32> {
    let d: Vec<u32> = c.iter().map(|&c| digit(c)).collect::<Option<_>>()?;
    if d[1] > 35 || d[2] > 9 || d[3..].iter().any(|&v| v < 10) { return None }
    Some(d[3..].iter().fold((d[0] * 36 + d[1]) * 10 + d[2], |n, v| n * 27 + v - 10))
}
fn unpack_six(mut n: u32) -> String {
    let mut c = [' '; 6];
    for i in (3..6).rev() { c[i] = letter(n % 27 + 10); n /= 27 }
    c[2] = letter(n % 10); n /= 10;
    c[1] = letter(n % 36); c[0] = letter(n / 36);
    c.iter().collect()
}
fn pack_call(call: &str) -> Option<u32> {
    let c = call.as_bytes();
    let lead = usize::from(!c.get(2).is_some_and(u8::is_ascii_digit) || c.len() < 3);
    if c.is_empty() || c.len() + lead > 6 || c.contains(&b' ') { return None }
    let mut p = [b' '; 6];
    p[lead..lead + c.len()].copy_from_slice(c);
    pack_six(&p)
}
fn unpack_call(n: u32) -> Option<String> {
    let c = unpack_six(n);
    let t = c.trim().to_string();
    (n < CALLS && !t.contains(' ')).then_some(t)
}

/// 15-bit hash of a callsign: `hashlittle` of Bob Jenkins' lookup3 (public domain) with 146 as the starting value.
pub fn hash(call: &str) -> u16 {
    let k = call.as_bytes();
    let word = |i: usize| (0..4).fold(0u32, |v, j| v | (*k.get(i + j).unwrap_or(&0) as u32) << (8 * j));
    let start = 0xdeadbeefu32.wrapping_add(k.len() as u32).wrapping_add(146);
    let (mut a, mut b, mut c, mut i) = (start, start, start, 0);
    while k.len() - i > 12 {
        a = a.wrapping_add(word(i)); b = b.wrapping_add(word(i + 4)); c = c.wrapping_add(word(i + 8));
        a = a.wrapping_sub(c) ^ c.rotate_left(4); c = c.wrapping_add(b);
        b = b.wrapping_sub(a) ^ a.rotate_left(6); a = a.wrapping_add(c);
        c = c.wrapping_sub(b) ^ b.rotate_left(8); b = b.wrapping_add(a);
        a = a.wrapping_sub(c) ^ c.rotate_left(16); c = c.wrapping_add(b);
        b = b.wrapping_sub(a) ^ a.rotate_left(19); a = a.wrapping_add(c);
        c = c.wrapping_sub(b) ^ b.rotate_left(4); b = b.wrapping_add(a);
        i += 12;
    }
    a = a.wrapping_add(word(i)); b = b.wrapping_add(word(i + 4)); c = c.wrapping_add(word(i + 8));
    c = (c ^ b).wrapping_sub(b.rotate_left(14)); a = (a ^ c).wrapping_sub(c.rotate_left(11)); b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16)); a = (a ^ c).wrapping_sub(c.rotate_left(4)); b = (b ^ a).wrapping_sub(a.rotate_left(14));
    c = (c ^ b).wrapping_sub(b.rotate_left(24));
    (c & 32767) as u16
}

impl Message {
    /// "K1ABC FN42 37", "PJ4/K1ABC 37" or "<PJ4/K1ABC> FK52UD 37".
    pub fn parse(text: &str) -> Option<Message> {
        let t = text.trim().to_ascii_uppercase();
        let w: Vec<&str> = t.split_whitespace().collect();
        let dbm = w.last()?.parse().ok()?;
        let m = match w[..] {
            [call, grid, _] if call.starts_with('<') => Message::Hashed { hash: hash(call.strip_prefix('<')?.strip_suffix('>')?), grid: grid.into(), dbm },
            [call, grid, _] => Message::Plain { call: call.into(), grid: grid.into(), dbm },
            [call, _] => Message::Compound { call: call.into(), dbm },
            _ => return None,
        };
        m.pack().map(|_| m)
    }

    pub fn pack(&self) -> Option<u64> {
        let (n, m) = match self {
            Message::Plain { call, grid, dbm } => {
                let g = grid.as_bytes();
                if g.len() != 4 || !g[..2].iter().all(|c| (b'A'..=b'R').contains(c)) || !g[2..].iter().all(u8::is_ascii_digit) || !power_ok(*dbm as i32) { return None }
                let v = |i: usize, z: u8| (g[i] - z) as u32;
                (pack_call(call)?, ((179 - 10 * v(0, b'A') - v(2, b'0')) * 180 + 10 * v(1, b'A') + v(3, b'0')) * 128 + *dbm as u32 + 64)
            }
            Message::Compound { call, dbm } => {
                if !power_ok(*dbm as i32) { return None }
                let (x, y) = call.split_once('/')?;
                let d = |s: &str| s.bytes().map(|c| digit(c).filter(|&v| v < 36)).collect::<Option<Vec<u32>>>();
                let (base, add) = match (pack_call(x), d(y)?.as_slice()) {
                    (Some(n), &[v]) => (n, SUFFIXES + v),
                    (Some(n), &[a @ 1..=9, b @ 0..=9]) => (n, SUFFIXES + 26 + 10 * a + b),
                    _ => {
                        let p = d(x)?;
                        if p.is_empty() || p.len() > 3 { return None }
                        (pack_call(y)?, (0..3 - p.len()).map(|_| 36).chain(p).fold(0, |n, v| 37 * n + v))
                    }
                };
                // the power is raised by 1 or 2, which never gives a legal value: that marks this kind of message
                (base, (add % 32768) * 128 + *dbm as u32 + 1 + add / 32768 + 64)
            }
            Message::Hashed { hash, grid, dbm } => {
                let g = grid.as_bytes();
                if g.len() != 6 || !g.iter().enumerate().all(|(i, c)| match i { 0 | 1 => (b'A'..=b'R').contains(c), 2 | 3 => c.is_ascii_digit(), _ => (b'A'..=b'X').contains(c) }) || !power_ok(*dbm as i32) { return None }
                // turned around by one place, a locator fits the places of a callsign
                (pack_six(&[g[1], g[2], g[3], g[4], g[5], g[0]])?, *hash as u32 * 128 + 63 - *dbm as u32)
            }
        };
        Some((n as u64) << 22 | m as u64)
    }

    /// None if no station could have sent these bits.
    pub fn unpack(bits: u64) -> Option<Message> {
        let (n, m) = ((bits >> 22) as u32, bits as u32 & 0x3FFFFF);
        let (field, power) = (m >> 7, (m & 127) as i32 - 64);
        if n >= CALLS { return None }
        let message = if power < 0 {
            let c: Vec<char> = unpack_six(n).chars().collect();
            Message::Hashed { hash: field as u16, grid: [c[5], c[0], c[1], c[2], c[3], c[4]].iter().collect(), dbm: u8::try_from(-power - 1).ok()? }
        } else if power_ok(power) {
            if field >= GRIDS { return None }
            let (a, b) = (179 - field / 180, field % 180);
            Message::Plain { call: unpack_call(n)?, grid: [letter(a / 10 + 10), letter(b / 10 + 10), letter(a % 10), letter(b % 10)].iter().collect(), dbm: power as u8 }
        } else {
            let high = [1, 2].into_iter().find(|h| power_ok(power - h))?;
            let (base, add) = (unpack_call(n)?, field + 32768 * (high as u32 - 1));
            let call = if add < SUFFIXES {
                let p: String = [add / 1369, add / 37 % 37, add % 37].iter().map(|&v| if v > 36 { '?' } else { letter(v) }).collect();
                format!("{}/{base}", p.trim_start())
            } else { match add - SUFFIXES { v @ 0..=35 => format!("{base}/{}", letter(v)), v @ 36..=125 => format!("{base}/{}", v - 26), _ => return None } };
            Message::Compound { call, dbm: (power - high) as u8 }
        };
        (message.pack() == Some(bits)).then_some(message)        // anything that would not be sent like this is refused
    }

    pub fn dbm(&self) -> u8 { match self { Message::Plain { dbm, .. } | Message::Compound { dbm, .. } | Message::Hashed { dbm, .. } => *dbm } }
}

/// Full callsigns heard so far, to fill in the hashed ones.
#[derive(Default, Clone)]
pub struct Calls(HashMap<u16, String>);
impl Calls {
    pub fn learn(&mut self, m: &Message) { if let Message::Plain { call, .. } | Message::Compound { call, .. } = m { self.0.insert(hash(call), call.clone()); } }
    pub fn text(&self, m: &Message) -> String {
        match m {
            Message::Hashed { hash, grid, dbm } => format!("<{}> {grid} {dbm}", self.0.get(hash).map_or("...", |c| c)),
            m => m.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(s: &str) -> Vec<u8> { s.bytes().filter(u8::is_ascii_digit).map(|c| c - b'0').collect() }

    #[test]
    fn the_example_of_the_wspr_user_guide() {
        let m = Message::parse("K1ABC FN42 37").unwrap().pack().unwrap();
        assert_eq!(m, 0xF70C238B0D1940 >> 6);
        assert_eq!(tones(m).to_vec(), row("330020001020131222100323133220200032012322002232110233210221321222033030301210212032132003\
            323032203020201023021112330231212221332000010320132222202332323320031222"));
        assert_eq!(Message::unpack(m).unwrap().to_string(), "K1ABC FN42 37");
    }

    #[test]
    fn agrees_with_other_encoders() {
        // from the tests of WsprSharp (Scott Harden) and wspr (Jeff Hlywa), both MIT
        for (text, want) in [
            ("W8ZLW AA00 3", "312200001000333222100103331022200032212322200032332231012023101220213210101210010232112003321230203222201223023130312013010001332000010100332200222112301120233020"),
            ("K1A FN34 33", "330022001200111020300301133000020210032120200030130231230203301220013210323210032212110001103232223022001221201312330011232203132202030320112200222132323120031222"),
            ("KA1BCD AA00 33", "332202023202111002102321111002022032232322202030310231032201321202033032121030230030332021103032203200203201221312132011230021332022230122110200002312123322231202"),
        ] { assert_eq!(tones(Message::parse(text).unwrap().pack().unwrap()).to_vec(), row(want), "{text}") }
    }

    #[test]
    fn hashes() {
        // published by RFzero
        assert_eq!(["OZ0RF", "OZ0RF/P", "OH0/OZ0RF"].map(hash), [3245, 26800, 25748]);
    }

    #[test]
    fn every_kind_comes_back() {
        for t in ["K1ABC FN42 37", "G4JNT IO90 0", "9A1A JN75 60", "PJ4/K1ABC 37", "F/G3CWI 23", "G3CWI/P 7", "G3CWI/9 7", "K1ABC/10 30", "K1ABC/99 30", "ZZZ/ZZ9ZZZ 60", "000/A0A 0"] {
            let m = Message::parse(t).unwrap_or_else(|| panic!("{t}"));
            assert_eq!(Message::unpack(m.pack().unwrap()).as_ref().map(|m| m.to_string()).as_deref(), Some(t));
        }
        let (mut calls, m) = (Calls::default(), Message::parse("<PJ4/K1ABC> FK52UD 37").unwrap());
        let m = Message::unpack(m.pack().unwrap()).unwrap();
        assert_eq!(calls.text(&m), "<...> FK52UD 37");
        calls.learn(&Message::parse("PJ4/K1ABC 37").unwrap());
        assert_eq!(calls.text(&m), "<PJ4/K1ABC> FK52UD 37");
        for t in ["K1ABC FN42 38", "K1ABC FZ42 37", "KABC FN42 37", "TOOLONG1 FN42 37", "PJ44/K1ABC 37", "K1ABC/P/P 3", "K1ABC", ""] { assert!(Message::parse(t).is_none(), "{t}") }
    }
}
