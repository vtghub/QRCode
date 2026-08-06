//! QR data modes and *optimal* text segmentation.
//!
//! Naive QR encoders emit everything as byte mode, even runs of digits or
//! uppercase letters that numeric/alphanumeric mode would pack far more
//! densely. This module instead runs a dynamic program over the input that
//! finds the true minimum-bit-cost split into mode segments — including
//! deciding, at every position, whether continuing the current mode or
//! paying a new segment's header cost is cheaper.
//!
//! The DP tracks 7 "channels": a flat Byte channel and a flat Kanji channel
//! (no per-character cost cycling), plus 3 Numeric sub-states and 2
//! Alphanumeric sub-states tracking how many characters into the current
//! packing group (3 digits/10 bits, 2 alphanumeric chars/11 bits) the run
//! is — because the *marginal* cost of the next character in a numeric or
//! alphanumeric run depends on that position (digits cost 4,3,3,4,3,3,...
//! bits each; alphanumeric chars cost 6,5,6,5,...), not just on the mode.

use crate::tables;
use crate::version::VersionRange;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
}

/// A contiguous run of the input, in one mode. `start`/`end` are byte
/// offsets into the original data (`end` exclusive); for `Kanji`, each
/// character is a 2-byte pair, so `end - start` is always even.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub mode: Mode,
    pub start: usize,
    pub end: usize,
}

/// A mode-tagged run of text, annotated with its bit cost — the shared shape
/// the encode and decode traces both report to callers (e.g. the web UI's
/// step-by-step breakdown). `start`/`end` are byte offsets into the *text*
/// each direction is describing: input bytes on encode, output bytes on
/// decode (identical for a successful round trip). `bit_cost` includes the
/// segment's 4-bit mode indicator and character-count indicator, not just
/// its packed data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentInfo {
    pub mode: Mode,
    pub start: usize,
    pub end: usize,
    pub bit_cost: u32,
}

pub fn is_numeric(b: u8) -> bool {
    b.is_ascii_digit()
}

pub fn is_alphanumeric(b: u8) -> bool {
    tables::alphanumeric_value(b).is_some()
}

/// Whether `data[i..i+2]` is a valid Shift-JIS-encoded kanji double-byte
/// pair, per the two lead-byte ranges (spec Annex H / JIS X 0208) the kanji
/// set occupies. The crate does not transcode UTF-8 to Shift-JIS itself —
/// callers who want Kanji-mode compaction must supply Shift-JIS bytes for
/// those characters; plain UTF-8/ASCII text simply never matches this and
/// falls back to Byte mode for non-ASCII runs, which is still correct, just
/// not maximally compact for CJK text.
pub fn kanji_pair_at(data: &[u8], i: usize) -> bool {
    if i + 1 >= data.len() {
        return false;
    }
    let hi = data[i];
    let lo = data[i + 1];
    let lead_ok = (0x81..=0x9F).contains(&hi) || (0xE0..=0xEB).contains(&hi);
    let trail_ok = (0x40..=0xFC).contains(&lo) && lo != 0x7F;
    lead_ok && trail_ok
}

/// Exact bit cost of encoding `len` characters in `mode` (data payload
/// only, excluding the 4-bit mode indicator and char-count indicator). Used
/// by this module's own brute-force cross-check tests, and by
/// `encoder.rs`/`decode/segments.rs` to build a `SegmentInfo` trace after
/// the fact — the real DP computes cost incrementally rather than via this
/// closed form, but this is the same formula and reproduces its numbers
/// exactly.
pub(crate) fn segment_data_bits(mode: Mode, len: usize) -> u32 {
    match mode {
        Mode::Numeric => {
            let groups = len / 3;
            let rem = len % 3;
            10 * groups as u32 + [0, 4, 7][rem]
        }
        Mode::Alphanumeric => {
            let pairs = len / 2;
            let rem = len % 2;
            11 * pairs as u32 + [0, 6][rem]
        }
        Mode::Byte => 8 * len as u32,
        Mode::Kanji => 13 * len as u32,
    }
}

fn header_bits(mode: Mode, range: VersionRange) -> u32 {
    4 + tables::char_count_bits(mode, range)
}

// DP channel indices.
const BYTE: usize = 0;
const NUM0: usize = 1;
const NUM1: usize = 2;
const NUM2: usize = 3;
const ALN0: usize = 4;
const ALN1: usize = 5;
const KANJI: usize = 6;
const NUM_CHANNELS: usize = 7;

fn channel_mode(c: usize) -> Mode {
    match c {
        BYTE => Mode::Byte,
        NUM0 | NUM1 | NUM2 => Mode::Numeric,
        ALN0 | ALN1 => Mode::Alphanumeric,
        KANJI => Mode::Kanji,
        _ => unreachable!("invalid channel index {c}"),
    }
}

fn channel_step(c: usize) -> usize {
    if c == KANJI { 2 } else { 1 }
}

#[derive(Debug, Clone, Copy)]
enum BackLink {
    /// This channel was reached by extending a run already active in
    /// `prev_channel` at the previous position.
    Extend(usize),
    /// This channel was reached by closing out whatever came before
    /// (`best[pos]`, any channel) and starting a fresh segment here,
    /// paying that mode's header cost.
    Start,
}

const INF: u32 = u32::MAX / 2;

/// Find the minimum-bit-cost segmentation of `data` into mode segments, for
/// character-count-indicator widths belonging to `range`. Returns the total
/// bit cost (mode indicators + char-count indicators + packed data for
/// every segment) and the segment list in input order.
pub fn optimal_segmentation(data: &[u8], range: VersionRange) -> (u32, Vec<Segment>) {
    let n = data.len();
    if n == 0 {
        return (0, Vec::new());
    }

    let mut cost = vec![[INF; NUM_CHANNELS]; n + 1];
    let mut back: Vec<[Option<BackLink>; NUM_CHANNELS]> = vec![[None; NUM_CHANNELS]; n + 1];
    let mut best = vec![INF; n + 1];
    let mut best_channel: Vec<Option<usize>> = vec![None; n + 1];
    best[0] = 0;

    let relax = |cost: &mut Vec<[u32; NUM_CHANNELS]>,
                 back: &mut Vec<[Option<BackLink>; NUM_CHANNELS]>,
                 target_pos: usize,
                 channel: usize,
                 candidate: u32,
                 link: BackLink| {
        if candidate < cost[target_pos][channel] {
            cost[target_pos][channel] = candidate;
            back[target_pos][channel] = Some(link);
        }
    };

    let finalize = |i: usize,
                    cost: &Vec<[u32; NUM_CHANNELS]>,
                    best: &mut Vec<u32>,
                    best_channel: &mut Vec<Option<usize>>| {
        if i == 0 {
            return;
        }
        let (val, idx) = (0..NUM_CHANNELS)
            .map(|c| (cost[i][c], c))
            .min_by_key(|&(v, _)| v)
            .unwrap();
        best[i] = val;
        best_channel[i] = Some(idx);
    };

    for i in 0..n {
        finalize(i, &cost, &mut best, &mut best_channel);
        let effective_best_i = best[i];
        let ci = cost[i]; // snapshot: `u32` row is `Copy`, avoids borrowing `cost` while mutating it below
        let b = data[i];

        // Byte mode: always eligible.
        {
            let h = header_bits(Mode::Byte, range);
            relax(
                &mut cost,
                &mut back,
                i + 1,
                BYTE,
                ci[BYTE] + 8,
                BackLink::Extend(BYTE),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                BYTE,
                effective_best_i + h + 8,
                BackLink::Start,
            );
        }

        if is_numeric(b) {
            let h = header_bits(Mode::Numeric, range);
            relax(
                &mut cost,
                &mut back,
                i + 1,
                NUM1,
                ci[NUM0] + 4,
                BackLink::Extend(NUM0),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                NUM2,
                ci[NUM1] + 3,
                BackLink::Extend(NUM1),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                NUM0,
                ci[NUM2] + 3,
                BackLink::Extend(NUM2),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                NUM1,
                effective_best_i + h + 4,
                BackLink::Start,
            );
        }

        if is_alphanumeric(b) {
            let h = header_bits(Mode::Alphanumeric, range);
            relax(
                &mut cost,
                &mut back,
                i + 1,
                ALN1,
                ci[ALN0] + 6,
                BackLink::Extend(ALN0),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                ALN0,
                ci[ALN1] + 5,
                BackLink::Extend(ALN1),
            );
            relax(
                &mut cost,
                &mut back,
                i + 1,
                ALN1,
                effective_best_i + h + 6,
                BackLink::Start,
            );
        }

        if kanji_pair_at(data, i) {
            let h = header_bits(Mode::Kanji, range);
            relax(
                &mut cost,
                &mut back,
                i + 2,
                KANJI,
                ci[KANJI] + 13,
                BackLink::Extend(KANJI),
            );
            relax(
                &mut cost,
                &mut back,
                i + 2,
                KANJI,
                effective_best_i + h + 13,
                BackLink::Start,
            );
        }
    }
    finalize(n, &cost, &mut best, &mut best_channel);

    let total_bits = best[n];

    // Reconstruct segments by walking back-pointers from (n, best_channel[n]).
    let mut segments = Vec::new();
    let mut end = n;
    let mut pos = n;
    let mut channel = best_channel[n].expect("byte mode is always reachable for non-empty input");
    loop {
        let step = channel_step(channel);
        let prev_pos = pos - step;
        match back[pos][channel].expect("every reachable state has a back-link") {
            BackLink::Extend(prev_channel) => {
                pos = prev_pos;
                channel = prev_channel;
            }
            BackLink::Start => {
                segments.push(Segment {
                    mode: channel_mode(channel),
                    start: prev_pos,
                    end,
                });
                end = prev_pos;
                if prev_pos == 0 {
                    break;
                }
                pos = prev_pos;
                channel = best_channel[prev_pos].expect("finalized for every position > 0");
            }
        }
    }
    segments.reverse();

    (total_bits, segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute_force_min_bits(data: &[u8], range: VersionRange) -> u32 {
        let n = data.len();
        if n == 0 {
            return 0;
        }
        // dp_bf[i] = min bits to encode data[0..i]
        let mut dp = vec![INF; n + 1];
        dp[0] = 0;
        for end in 1..=n {
            for start in 0..end {
                let len = end - start;
                let slice = &data[start..end];
                for &mode in &[Mode::Numeric, Mode::Alphanumeric, Mode::Byte] {
                    let eligible = match mode {
                        Mode::Numeric => slice.iter().all(|&b| is_numeric(b)),
                        Mode::Alphanumeric => slice.iter().all(|&b| is_alphanumeric(b)),
                        Mode::Byte => true,
                        Mode::Kanji => false,
                    };
                    if !eligible {
                        continue;
                    }
                    let cost = dp[start] + header_bits(mode, range) + segment_data_bits(mode, len);
                    if cost < dp[end] {
                        dp[end] = cost;
                    }
                }
            }
        }
        dp[n]
    }

    #[test]
    fn matches_brute_force_on_exhaustive_short_strings() {
        let range = VersionRange::R1_9;
        let alphabet = b"0A a!9";
        // All strings of length 0..=5 over a small mixed alphabet (digits,
        // alnum-eligible, lowercase, punctuation) — small enough to brute
        // force exhaustively, varied enough to exercise every mode
        // transition and both numeric/alphanumeric sub-states.
        fn strings_of_len(alphabet: &[u8], len: usize) -> Vec<Vec<u8>> {
            if len == 0 {
                return vec![vec![]];
            }
            let mut out = Vec::new();
            for rest in strings_of_len(alphabet, len - 1) {
                for &c in alphabet {
                    let mut s = rest.clone();
                    s.push(c);
                    out.push(s);
                }
            }
            out
        }

        for len in 0..=5 {
            for s in strings_of_len(alphabet, len) {
                let (dp_bits, segments) = optimal_segmentation(&s, range);
                let bf_bits = brute_force_min_bits(&s, range);
                assert_eq!(dp_bits, bf_bits, "mismatch for {s:?}");

                // Segments must cover the input exactly, in order, with no gaps.
                let mut pos = 0;
                let mut recomputed = 0u32;
                for seg in &segments {
                    assert_eq!(seg.start, pos);
                    assert!(seg.end > seg.start);
                    recomputed += header_bits(seg.mode, range)
                        + segment_data_bits(seg.mode, seg.end - seg.start);
                    pos = seg.end;
                }
                assert_eq!(pos, s.len());
                assert_eq!(
                    recomputed, dp_bits,
                    "segment list bit sum mismatch for {s:?}"
                );
            }
        }
    }

    #[test]
    fn pure_numeric_run_uses_numeric_mode() {
        let (_, segments) = optimal_segmentation(b"0123456789", VersionRange::R1_9);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].mode, Mode::Numeric);
    }

    #[test]
    fn pure_alphanumeric_run_uses_alphanumeric_mode() {
        let (_, segments) = optimal_segmentation(b"HELLO WORLD", VersionRange::R1_9);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].mode, Mode::Alphanumeric);
    }

    #[test]
    fn lowercase_forces_byte_mode() {
        let (_, segments) = optimal_segmentation(b"hello", VersionRange::R1_9);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].mode, Mode::Byte);
    }

    #[test]
    fn mixed_content_splits_into_multiple_segments() {
        // A long digit run should switch to numeric mode even embedded in
        // otherwise byte-mode text, since the header cost is amortized.
        let data = b"item-code:0000000000000000-end";
        let (dp_bits, segments) = optimal_segmentation(data, VersionRange::R1_9);
        assert!(segments.iter().any(|s| s.mode == Mode::Numeric));
        let bf_bits = brute_force_min_bits(data, VersionRange::R1_9);
        assert_eq!(dp_bits, bf_bits);
    }
}
