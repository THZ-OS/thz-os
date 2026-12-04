//! Pure `no_std` Shannon entropy calculation using IEEE-754 `fast_log2`.

use alloc::string::String;

/// Pure `no_std` base-2 logarithm for positive finite `f64`.
#[inline]
pub fn fast_log2(x: f64) -> f64 {
    if x <= 0.0 || x.is_nan() {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7FF) as i32) - 1023;
    // Normalize mantissa m into [1.0, 2.0)
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1023u64 << 52);
    let m = f64::from_bits(mant_bits);
    // Transform z = (m - 1) / (m + 1) in [0, 1/3); ln(m) = 2 * (z + z^3/3 + z^5/5 + z^7/7)
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let ln_m = 2.0 * z * (1.0 + z2 * (1.0 / 3.0 + z2 * (1.0 / 5.0 + z2 / 7.0)));
    const INV_LN2: f64 = 1.4426950408889634;
    (exp as f64) + ln_m * INV_LN2
}

/// Compute Shannon entropy in bits/byte (`0.0..=8.0`).
pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let total = data.len() as f64;
    let mut ent = 0.0f64;
    for &c in &counts {
        if c > 0 {
            let p = (c as f64) / total;
            ent -= p * fast_log2(p);
        }
    }
    ent.clamp(0.0, 8.0)
}

/// ASCII bar visualization for CLI/UI entropy reports.
pub fn entropy_bar(entropy: f64, width: usize) -> String {
    let filled = ((entropy / 8.0) * (width as f64) + 0.5) as usize;
    let filled = filled.min(width);
    let mut s = String::with_capacity(width + 2);
    s.push('[');
    for i in 0..width {
        s.push(if i < filled { '#' } else { '.' });
    }
    s.push(']');
    s
}

/// Heuristic: sections >= 7.2 bits/byte are likely packed or encrypted.
pub fn is_packed_suspect(entropy: f64) -> bool {
    entropy >= 7.2
}
