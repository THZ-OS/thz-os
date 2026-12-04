//! Magic-byte file carving from raw disk/memory images.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use thz_kernel::Vfs;

use crate::sha256::sha256_hex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarvedFile {
    pub index: usize,
    pub kind: &'static str,
    pub ext: &'static str,
    pub offset: usize,
    pub size: usize,
    pub sha256: String,
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Scan `raw` for known file signatures (`PNG`, `JPEG`, `PDF`, `ZIP`, `SQLite3`, `PE32`, `ELF`).
pub fn carve_bytes(raw: &[u8]) -> Vec<CarvedFile> {
    const MAX_CARVE: usize = 4 * 1024 * 1024;
    let mut out = Vec::new();
    let mut pos = 0usize;

    while pos + 8 <= raw.len() {
        let rest = &raw[pos..];
        let mut matched: Option<(&'static str, &'static str, usize)> = None;

        if rest.starts_with(b"\x89PNG\r\n\x1a\n") {
            let cap = rest.len().min(MAX_CARVE);
            if let Some(iend) = find_subslice(&rest[..cap], b"IEND") {
                let sz = (iend + 8).min(cap);
                matched = Some(("PNG Image", "png", sz));
            }
        } else if rest.starts_with(&[0xFF, 0xD8, 0xFF]) {
            let cap = rest.len().min(MAX_CARVE);
            if let Some(eoi) = find_subslice(&rest[3..cap], &[0xFF, 0xD9]) {
                matched = Some(("JPEG Image", "jpg", eoi + 5));
            }
        } else if rest.starts_with(b"%PDF-") {
            let cap = rest.len().min(MAX_CARVE);
            if let Some(eof) = find_subslice(&rest[..cap], b"%%EOF") {
                let mut sz = eof + 5;
                if rest.get(sz) == Some(&b'\r') { sz += 1; }
                if rest.get(sz) == Some(&b'\n') { sz += 1; }
                matched = Some(("PDF Document", "pdf", sz.min(cap)));
            }
        } else if rest.starts_with(b"PK\x03\x04") {
            let cap = rest.len().min(MAX_CARVE);
            if let Some(eocd) = find_subslice(&rest[..cap], b"PK\x05\x06") {
                if eocd + 22 <= cap {
                    let cmt_len = u16::from_le_bytes([rest[eocd + 20], rest[eocd + 21]]) as usize;
                    let sz = (eocd + 22 + cmt_len).min(cap);
                    matched = Some(("ZIP Archive", "zip", sz));
                }
            }
        } else if rest.starts_with(b"SQLite format 3\0") && rest.len() >= 100 {
            let pg_sz = u16::from_be_bytes([rest[16], rest[17]]) as usize;
            let pg_sz = if pg_sz == 1 { 65536 } else { pg_sz.max(512) };
            let pg_cnt = u32::from_be_bytes([rest[28], rest[29], rest[30], rest[31]]) as usize;
            let sz = (pg_sz.saturating_mul(pg_cnt.max(1))).min(rest.len()).min(MAX_CARVE);
            matched = Some(("SQLite3 DB", "sqlite", sz));
        } else if rest.starts_with(b"MZ") && rest.len() >= 64 {
            let lfanew = u32::from_le_bytes([rest[0x3C], rest[0x3D], rest[0x3E], rest[0x3F]]) as usize;
            if lfanew < 4096 && lfanew + 24 <= rest.len() && &rest[lfanew..lfanew + 4] == b"PE\0\0" {
                let num_sec = u16::from_le_bytes([rest[lfanew + 6], rest[lfanew + 7]]) as usize;
                let opt_sz = u16::from_le_bytes([rest[lfanew + 20], rest[lfanew + 21]]) as usize;
                let sec_off = lfanew + 24 + opt_sz;
                let mut max_end = (sec_off + num_sec * 40).min(rest.len());
                for i in 0..num_sec.min(32) {
                    let s = sec_off + i * 40;
                    if s + 40 > rest.len() { break; }
                    let rsz = u32::from_le_bytes([rest[s + 16], rest[s + 17], rest[s + 18], rest[s + 19]]) as usize;
                    let rptr = u32::from_le_bytes([rest[s + 20], rest[s + 21], rest[s + 22], rest[s + 23]]) as usize;
                    max_end = max_end.max(rptr.saturating_add(rsz));
                }
                matched = Some(("PE Executable", "exe", max_end.min(rest.len()).min(MAX_CARVE)));
            }
        } else if rest.starts_with(b"\x7FELF") && rest.len() >= 52 {
            if (rest[4] == 1 || rest[4] == 2) && (rest[5] == 1 || rest[5] == 2) {
                let sz = rest.len().min(4096);
                matched = Some(("ELF Binary", "elf", sz));
            }
        }

        if let Some((kind, ext, sz)) = matched {
            if sz > 0 {
                let idx = out.len();
                let hash = sha256_hex(&raw[pos..pos + sz]);
                out.push(CarvedFile {
                    index: idx,
                    kind,
                    ext,
                    offset: pos,
                    size: sz,
                    sha256: hash,
                });
                pos += sz;
                continue;
            }
        }
        pos += 1;
    }

    out
}

/// Carve embedded files from `raw` and write them to `out_dir` inside `Vfs`.
pub fn carve_to_vfs(
    vfs: &mut Vfs,
    raw: &[u8],
    out_dir: &str,
    now_ms: u64,
) -> Result<Vec<(CarvedFile, String)>, String> {
    let norm = Vfs::normalize_path("/", out_dir);
    vfs.mkdir_p(&norm, 0o755, now_ms)
        .map_err(|e| format!("mkdir {}: {}", norm, e))?;
    let carved = carve_bytes(raw);
    let mut results = Vec::with_capacity(carved.len());
    for item in carved {
        let fname = format!("{}/carved_{:03}.{}", norm, item.index, item.ext);
        let slice = &raw[item.offset..item.offset + item.size];
        vfs.write_file(&fname, slice, 0o644, now_ms)
            .map_err(|e| format!("write {}: {}", fname, e))?;
        results.push((item, fname));
    }
    Ok(results)
}
