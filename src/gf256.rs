//! GF(2^8) arithmetic for the field ISO/IEC 18004 specifies for Reed–Solomon:
//! primitive polynomial `x^8 + x^4 + x^3 + x^2 + 1` (`0x11D`), generator `α = 2`.

use std::sync::OnceLock;

const PRIMITIVE_POLY: u16 = 0x11D;

struct Tables {
    /// `exp[i] = α^i`. Doubled past 255 (the field's multiplicative order) so
    /// `mul`/`div` can index `exp[log_a + log_b]` directly without `% 255`.
    exp: [u8; 512],
    /// `log[a] = i` such that `α^i == a`, for `a != 0`. `log[0]` is unused.
    log: [u8; 256],
}

fn build_tables() -> Tables {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    for (i, slot) in exp.iter_mut().enumerate().take(255) {
        *slot = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= PRIMITIVE_POLY;
        }
    }
    for i in 255..512 {
        exp[i] = exp[i - 255];
    }
    Tables { exp, log }
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build_tables)
}

/// `α^exponent`, for the field's generator `α = 2`.
pub fn exp(exponent: u32) -> u8 {
    tables().exp[(exponent % 255) as usize]
}

/// Discrete log base `α` of a nonzero field element.
pub fn log(a: u8) -> u8 {
    debug_assert!(a != 0, "log(0) is undefined in GF(256)");
    tables().log[a as usize]
}

/// Field multiplication.
pub fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    exp(log(a) as u32 + log(b) as u32)
}

/// Field division. Panics if `b == 0`.
pub fn div(a: u8, b: u8) -> u8 {
    assert!(b != 0, "division by zero in GF(256)");
    if a == 0 {
        return 0;
    }
    mul(a, inv(b))
}

/// Multiplicative inverse. Panics if `a == 0`.
pub fn inv(a: u8) -> u8 {
    assert!(a != 0, "0 has no multiplicative inverse in GF(256)");
    exp(255 - log(a) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_log_are_inverses() {
        for a in 1..=255u8 {
            assert_eq!(exp(log(a) as u32), a, "exp(log({a})) != {a}");
        }
    }

    #[test]
    fn mul_by_zero_is_zero() {
        for a in 0..=255u8 {
            assert_eq!(mul(a, 0), 0);
            assert_eq!(mul(0, a), 0);
        }
    }

    #[test]
    fn mul_by_one_is_identity() {
        for a in 0..=255u8 {
            assert_eq!(mul(a, 1), a);
        }
    }

    #[test]
    fn inverse_round_trips() {
        for a in 1..=255u8 {
            assert_eq!(mul(a, inv(a)), 1, "a * inv(a) != 1 for a={a}");
        }
    }

    #[test]
    fn div_undoes_mul() {
        for a in 1..=255u8 {
            for b in 1..=255u8 {
                assert_eq!(div(mul(a, b), b), a);
            }
        }
    }

    #[test]
    fn multiplication_is_commutative_and_associative_sample() {
        let samples = [1u8, 2, 3, 17, 100, 255, 128, 64];
        for &a in &samples {
            for &b in &samples {
                assert_eq!(mul(a, b), mul(b, a));
                for &c in &samples {
                    assert_eq!(mul(mul(a, b), c), mul(a, mul(b, c)));
                }
            }
        }
    }
}
