//! Finds the most likely messages for 162 uncertain bits.
//!
//! The code's memory of 32 bits is too long for the Viterbi algorithm. This one goes through the message bit by bit and keeps the best
//! few thousand beginnings. Because sending starts and ends with an empty encoder, it can also be done from the end, and
//! a message that is lost in one direction is often found in the other.
use crate::protocol::{POLY, STEPS, SYMBOLS};

/// `llr[i]` is ln(P(bit is 0) / P(bit is 1)) for coded bit i, in the order of the encoder. Gives up to `keep` messages, the best first.
pub fn decode(llr: &[f32; SYMBOLS], width: usize, keep: usize) -> Vec<u64> {
    // what a step costs for each pair of coded bits: only what goes against the evidence counts
    let mut cost = [[0f32; 4]; STEPS];
    for (i, c) in cost.iter_mut().enumerate() {
        for (pair, c) in c.iter_mut().enumerate() {
            for j in 0..2 { let l = llr[2 * i + j]; *c += if pair >> j & 1 == 0 { (-l).max(0.0) } else { l.max(0.0) } }
        }
    }
    let mut all = search(&cost, width, keep, false);
    all.extend(search(&cost, width, keep, true));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by_key(|a| a.1);
    all.truncate(keep);
    all.into_iter().map(|a| a.1).collect()
}

fn search(cost: &[[f32; 4]; STEPS], width: usize, keep: usize, backwards: bool) -> Vec<(f32, u64)> {
    // Bit 49 - i of the message goes in at step i. At step i the encoder holds the message bits of steps i-31 to i.
    let pair = |message: u64, i: usize| {
        let reg = ((message as u128) << 31 >> (80 - i)) as u32;
        ((reg & POLY[0]).count_ones() & 1 | (reg & POLY[1]).count_ones() << 1 & 2) as usize
    };
    let mut now: Vec<(f32, u64)> = Vec::with_capacity(2 * width);
    let mut next = Vec::with_capacity(2 * width);
    now.push((0.0, 0));
    for s in 0..STEPS {
        let i = if backwards { STEPS - 1 - s } else { s };
        if s < 50 {
            let bit = if backwards { 1u64 << s } else { 1u64 << (49 - s) };
            next.clear();
            for &(c, m) in &now { for m in [m, m | bit] { next.push((c + cost[i][pair(m, i)], m)) } }
            if next.len() > width { next.select_nth_unstable_by(width, |a, b| a.0.total_cmp(&b.0)); next.truncate(width) }
            std::mem::swap(&mut now, &mut next);
        } else {
            for (c, m) in &mut now { *c += cost[i][pair(*m, i)] }
        }
    }
    if now.len() > keep { now.select_nth_unstable_by(keep, |a, b| a.0.total_cmp(&b.0)); now.truncate(keep) }
    now
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::convolve;

    #[test]
    fn finds_a_message_with_many_wrong_bits() {
        for m in [0u64, 0x3FFFFFFFFFFFF, 0x3DC308E2C3465] {
            let sent = convolve(m);
            let mut llr = [0f32; SYMBOLS];
            for (i, l) in llr.iter_mut().enumerate() { *l = (1.0 - 2.0 * sent[i] as f32) * if i % 6 == 1 { -0.7 } else { 1.0 } }
            assert_eq!(decode(&llr, 500, 3)[0], m);
        }
    }
}
