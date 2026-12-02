//! Pure-Rust `no_std` IEEE CRC32 and LZSS byte-stream compressor/decompressor.

use alloc::vec::Vec;

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Compresses `input` using a simple, fast LZSS token stream:
/// - Flag byte (8 bits, LSB first): `1` = backreference `(dist_u16_le, len_minus_3_u8)`, `0` = literal `u8`.
pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 2 + 16);
    let mut pos = 0usize;

    while pos < input.len() {
        let flag_idx = out.len();
        out.push(0);
        let mut flags = 0u8;

        for bit in 0..8 {
            if pos >= input.len() {
                break;
            }
            let search_start = pos.saturating_sub(4095);
            let max_len = (input.len() - pos).min(258);
            let mut best_dist = 0usize;
            let mut best_len = 0usize;

            if max_len >= 3 {
                let mut cand = search_start;
                while cand < pos {
                    if input[cand] == input[pos]
                        && input[cand + 1] == input[pos + 1]
                        && input[cand + 2] == input[pos + 2]
                    {
                        let mut l = 3usize;
                        while l < max_len && input[cand + l] == input[pos + l] {
                            l += 1;
                        }
                        if l > best_len {
                            best_len = l;
                            best_dist = pos - cand;
                            if best_len == max_len {
                                break;
                            }
                        }
                    }
                    cand += 1;
                }
            }

            if best_len >= 3 && best_dist > 0 {
                flags |= 1 << bit;
                out.extend_from_slice(&(best_dist as u16).to_le_bytes());
                out.push((best_len - 3) as u8);
                pos += best_len;
            } else {
                out.push(input[pos]);
                pos += 1;
            }
        }
        out[flag_idx] = flags;
    }

    out
}

/// Decompresses an LZSS stream into a buffer up to `expected_len` bytes,
/// returning `None` on truncated or out-of-bounds backreferences.
pub fn decompress(input: &[u8], expected_len: usize) -> Option<Vec<u8>> {
    if expected_len > 64 * 1024 * 1024 {
        return None;
    }
    let mut out = Vec::with_capacity(expected_len);
    let mut pos = 0usize;

    while out.len() < expected_len {
        let flags = *input.get(pos)?;
        pos += 1;
        for bit in 0..8 {
            if out.len() >= expected_len {
                break;
            }
            if (flags & (1 << bit)) != 0 {
                let d0 = *input.get(pos)?;
                let d1 = *input.get(pos + 1)?;
                let len_m3 = *input.get(pos + 2)?;
                pos += 3;
                let dist = u16::from_le_bytes([d0, d1]) as usize;
                let len = (len_m3 as usize) + 3;
                if dist == 0 || dist > out.len() || out.len() + len > expected_len {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - dist];
                    out.push(b);
                }
            } else {
                let b = *input.get(pos)?;
                pos += 1;
                out.push(b);
            }
        }
    }

    Some(out)
}
