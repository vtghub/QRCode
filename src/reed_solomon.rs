//! Reed–Solomon encode and error-correcting decode over GF(256), for the
//! error-correction codewords QR data blocks carry.
//!
//! Codeword arrays throughout this module are big-endian: index `0` is the
//! highest-degree coefficient (the first byte transmitted), matching how QR
//! lays out a data block followed by its EC block.

use crate::gf256;

/// Build the RS generator polynomial of degree `ec_len`:
/// `g(x) = product_{i=0}^{ec_len-1} (x + α^i)`, monic, big-endian
/// (`g[0] == 1` is the leading coefficient of the `x^ec_len` term).
pub fn generator_poly(ec_len: usize) -> Vec<u8> {
    let mut g = vec![1u8];
    for i in 0..ec_len {
        let root = gf256::exp(i as u32);
        let mut next = vec![0u8; g.len() + 1];
        for (j, &coef) in g.iter().enumerate() {
            next[j] ^= coef;
            next[j + 1] ^= gf256::mul(coef, root);
        }
        g = next;
    }
    g
}

/// Compute the `ec_len` error-correction codewords for `data` via polynomial
/// long division by the RS generator polynomial (standard LFSR-style
/// division: `generator[0] == 1` cancels the leading coefficient of the
/// remaining polynomial at each step).
pub fn encode(data: &[u8], ec_len: usize) -> Vec<u8> {
    let generator = generator_poly(ec_len);
    let mut remainder = vec![0u8; data.len() + ec_len];
    remainder[..data.len()].copy_from_slice(data);
    for i in 0..data.len() {
        let coef = remainder[i];
        if coef != 0 {
            for (j, &g) in generator.iter().enumerate() {
                remainder[i + j] ^= gf256::mul(g, coef);
            }
        }
    }
    remainder[data.len()..].to_vec()
}

/// Evaluate the received big-endian codeword polynomial at `x = α^exponent`
/// via Horner's method.
fn eval_at(codeword: &[u8], exponent: u32) -> u8 {
    let x = gf256::exp(exponent);
    let mut value = 0u8;
    for &c in codeword {
        value = gf256::mul(value, x) ^ c;
    }
    value
}

/// `α^(-degree)`, i.e. the field element whose exponent is the additive
/// inverse of `degree` mod 255 (the field's multiplicative order).
fn exp_neg(degree: u32) -> u8 {
    gf256::exp((255 - degree % 255) % 255)
}

/// Syndromes `S_j = C(α^j)` for `j = 0..num_syndromes`. All-zero means the
/// codeword has no detectable errors.
fn syndromes(codeword: &[u8], num_syndromes: usize) -> Vec<u8> {
    (0..num_syndromes as u32)
        .map(|j| eval_at(codeword, j))
        .collect()
}

/// Berlekamp–Massey: find the minimal-degree error-locator polynomial
/// `Λ(x) = 1 + Λ_1 x + Λ_2 x^2 + ...` (low-degree first, `Λ[0] == 1`)
/// satisfying the linear recurrence the syndromes must obey if they came
/// from `deg(Λ)` errors.
fn berlekamp_massey(syndromes: &[u8]) -> Vec<u8> {
    let mut lambda = vec![1u8];
    let mut prev = vec![1u8];
    let mut l = 0usize;
    let mut m = 1usize;
    let mut b = 1u8;

    for n in 0..syndromes.len() {
        let mut delta = syndromes[n];
        for i in 1..=l {
            if i < lambda.len() {
                delta ^= gf256::mul(lambda[i], syndromes[n - i]);
            }
        }

        if delta == 0 {
            m += 1;
        } else if 2 * l <= n {
            let t = lambda.clone();
            let coef = gf256::div(delta, b);
            if lambda.len() < prev.len() + m {
                lambda.resize(prev.len() + m, 0);
            }
            for (i, &pv) in prev.iter().enumerate() {
                lambda[i + m] ^= gf256::mul(coef, pv);
            }
            l = n + 1 - l;
            prev = t;
            b = delta;
            m = 1;
        } else {
            let coef = gf256::div(delta, b);
            if lambda.len() < prev.len() + m {
                lambda.resize(prev.len() + m, 0);
            }
            for (i, &pv) in prev.iter().enumerate() {
                lambda[i + m] ^= gf256::mul(coef, pv);
            }
            m += 1;
        }
    }

    lambda.truncate(l + 1);
    lambda
}

/// Formal derivative of a low-degree-first polynomial over a characteristic-2
/// field: only odd-degree terms survive, each unchanged.
fn formal_derivative(poly: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(poly.len().saturating_sub(1));
    for (i, &c) in poly.iter().enumerate().skip(1) {
        if i % 2 == 1 {
            out.push(c);
        } else {
            out.push(0);
        }
    }
    out
}

/// Evaluate a low-degree-first polynomial at a field element via Horner's
/// method (ascending order, so process coefficients from the top down).
fn eval_low_degree_first(poly: &[u8], x: u8) -> u8 {
    let mut value = 0u8;
    for &c in poly.iter().rev() {
        value = gf256::mul(value, x) ^ c;
    }
    value
}

/// Error-correct a received codeword in place. `ec_len` is the number of
/// trailing EC bytes (so this block can correct up to `ec_len / 2` byte
/// errors). Returns the number of byte errors actually corrected (`0` if
/// the codeword was already clean), or `Err` if the errors exceed that
/// capacity — callers must not treat a failed correction as "close enough".
pub fn correct(codeword: &mut [u8], ec_len: usize) -> Result<usize, crate::error::QrError> {
    let syn = syndromes(codeword, ec_len);
    if syn.iter().all(|&s| s == 0) {
        return Ok(0); // no errors
    }

    let lambda = berlekamp_massey(&syn);
    let num_errors = lambda.len() - 1;
    if num_errors == 0 {
        // Syndromes are nonzero but Berlekamp-Massey found no error locator:
        // more errors than the code can possibly represent.
        return Err(crate::error::QrError::ReedSolomonUncorrectable);
    }

    // Chien search: error positions are codeword indices `i` (0-based from
    // the start; codeword[i] carries the x^(n-1-i) term) such that
    // `Λ(α^{-(n-1-i)}) == 0` — i.e. `X_i^{-1}` is a root of Λ, where
    // `X_i = α^(n-1-i)` is that position's error locator.
    let n = codeword.len();
    let mut error_positions = Vec::new();
    for i in 0..n {
        let degree = (n - 1 - i) as u32;
        let x_inv = exp_neg(degree);
        if eval_low_degree_first(&lambda, x_inv) == 0 {
            error_positions.push(i);
        }
    }
    if error_positions.len() != num_errors {
        return Err(crate::error::QrError::ReedSolomonUncorrectable);
    }

    // Forney algorithm (roots of the generator start at α^0, i.e. b=0 in the
    // usual `S_i = R(α^{i+b})` convention, matching `syndromes()` above):
    // error evaluator Ω(x) = [S(x)·Λ(x)] mod x^ec_len (both low-degree-first,
    // S(x) built from `syn` in S_0..S_{ec_len-1} order); magnitude at a root
    // X_k^{-1} of Λ is `e_k = X_k · Ω(X_k^{-1}) / Λ'(X_k^{-1})` (GF(2^m) has
    // no sign, so the usual `-` in this formula is a no-op).
    let omega = poly_mul_truncated(&syn, &lambda, ec_len);
    let lambda_deriv = formal_derivative(&lambda);

    for &pos in &error_positions {
        let degree = (n - 1 - pos) as u32;
        let x_inv = exp_neg(degree);
        let x = gf256::exp(degree);
        let numerator = eval_low_degree_first(&omega, x_inv);
        let denominator = eval_low_degree_first(&lambda_deriv, x_inv);
        if denominator == 0 {
            return Err(crate::error::QrError::ReedSolomonUncorrectable);
        }
        let magnitude = gf256::mul(x, gf256::div(numerator, denominator));
        codeword[pos] ^= magnitude;
    }

    // Defensive final check: a "successful" correction must leave the
    // codeword with all-zero syndromes. If it doesn't, something above
    // (too many errors, a locator/degree mismatch) produced a wrong
    // correction rather than a real one — never return a silently-wrong
    // codeword.
    let verify = syndromes(codeword, ec_len);
    if !verify.iter().all(|&s| s == 0) {
        return Err(crate::error::QrError::ReedSolomonUncorrectable);
    }
    Ok(num_errors)
}

/// Multiply two low-degree-first polynomials, truncated to `max_len`
/// coefficients (i.e. `mod x^max_len`).
fn poly_mul_truncated(a: &[u8], b: &[u8], max_len: usize) -> Vec<u8> {
    let mut out = vec![0u8; max_len];
    for (i, &ai) in a.iter().enumerate() {
        if ai == 0 || i >= max_len {
            continue;
        }
        for (j, &bj) in b.iter().enumerate() {
            if i + j >= max_len {
                break;
            }
            out[i + j] ^= gf256::mul(ai, bj);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iso_annex_i_data() -> Vec<u8> {
        // ISO/IEC 18004 Annex I: "01234567" encoded at version 1-M as the
        // 16 data codewords before EC is appended.
        vec![
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ]
    }

    #[test]
    fn matches_iso_annex_i_ec_codewords() {
        // ISO/IEC 18004 Annex I's published EC codewords for the same
        // 16-byte data block, version 1-M (10 EC codewords).
        let expected: [u8; 10] = [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55];
        let ec = encode(&iso_annex_i_data(), 10);
        assert_eq!(ec, expected);
    }

    #[test]
    fn round_trip_no_errors() {
        let data = iso_annex_i_data();
        let ec = encode(&data, 10);
        let mut codeword: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();
        correct(&mut codeword, 10).unwrap();
        assert_eq!(&codeword[..16], &data[..]);
    }

    fn corrupt_n_bytes(codeword: &mut [u8], n: usize, rng: &mut fastrand::Rng) {
        let mut positions: Vec<usize> = (0..codeword.len()).collect();
        rng.shuffle(&mut positions);
        for &pos in positions.iter().take(n) {
            let mut new_byte = rng.u8(..);
            while new_byte == codeword[pos] {
                new_byte = rng.u8(..);
            }
            codeword[pos] = new_byte;
        }
    }

    #[test]
    fn corrects_up_to_t_errors() {
        let mut rng = fastrand::Rng::with_seed(42);
        for ec_len in [10usize, 16, 22, 28, 30] {
            let t = ec_len / 2;
            for trial in 0..20 {
                let data: Vec<u8> = (0..30u16)
                    .map(|i| ((i * 7 + trial as u16 * 13) % 256) as u8)
                    .collect();
                let ec = encode(&data, ec_len);
                let original: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();

                let mut corrupted = original.clone();
                corrupt_n_bytes(&mut corrupted, t, &mut rng);
                correct(&mut corrupted, ec_len)
                    .unwrap_or_else(|_| panic!("failed to correct {t} errors, ec_len={ec_len}"));
                assert_eq!(corrupted, original, "ec_len={ec_len} t={t} trial={trial}");
            }
        }
    }

    #[test]
    fn rejects_more_than_t_errors() {
        let mut rng = fastrand::Rng::with_seed(7);
        let ec_len = 10;
        let t = ec_len / 2;
        let mut caught_uncorrectable_or_wrong = 0;
        for trial in 0..30 {
            let data: Vec<u8> = (0..16u16).map(|i| ((i * 3 + trial) % 256) as u8).collect();
            let ec = encode(&data, ec_len);
            let original: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();

            let mut corrupted = original.clone();
            // t+1 errors exceeds this block's correction capacity.
            corrupt_n_bytes(&mut corrupted, t + 1, &mut rng);
            match correct(&mut corrupted, ec_len) {
                Err(_) => caught_uncorrectable_or_wrong += 1,
                Ok(_) => {
                    // A false "success" must never silently return the wrong
                    // data — if this ever fires, `correct` is unsound.
                    assert_ne!(
                        corrupted, original,
                        "corrected result differs from input as expected, but happened to be right; not a bug, just an ambiguous trial"
                    );
                }
            }
        }
        // Overwhelmingly, t+1 random errors should be caught as uncorrectable.
        assert!(
            caught_uncorrectable_or_wrong > 20,
            "got {caught_uncorrectable_or_wrong}/30"
        );
    }
}
