//! Read-only forensic disk/partition inspector (`MBR`, `GPT`, `FAT16/32`, `NTFS`)
//! and built-in deterministic forensic disk image generator.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

fn u16_le(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

fn u32_le(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

fn u64_le(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3], d[o + 4], d[o + 5], d[o + 6], d[o + 7]])
}

/// Inspect a raw disk or partition image in strict read-only mode.
pub fn inspect_disk_image(raw: &[u8]) -> String {
    let mut out = format!("=== THZ-BSD Read-Only Disk Forensic Inspector ({} bytes) ===\n", raw.len());
    if raw.len() < 512 {
        out.push_str("Image smaller than 512-byte sector.\n");
        return out;
    }

    let sig = u16_le(raw, 510);
    out.push_str(&format!("Sector 0 Signature : {:#06x} ({})\n", sig, if sig == 0xAA55 { "valid 0xAA55" } else { "non-standard" }));

    if raw.len() >= 1024 && &raw[512..520] == b"EFI PART" {
        let part_count = u32_le(raw, 512 + 80);
        out.push_str(&format!("Partition Table    : GPT (EFI PART, {} max entries)\n", part_count));
    }

    // NTFS Boot Sector
    if &raw[3..11] == b"NTFS    " {
        let bps = u16_le(raw, 11);
        let spc = raw[13];
        let total_sec = u64_le(raw, 0x28);
        let mft_lcn = u64_le(raw, 0x30);
        let mft_mirr = u64_le(raw, 0x38);
        let serial = u64_le(raw, 0x48);
        out.push_str("Filesystem         : NTFS\n");
        out.push_str(&format!("Bytes/Sector       : {}\nSectors/Cluster    : {}\n", bps, spc));
        out.push_str(&format!("Total Sectors      : {}\n$MFT Cluster       : {}\n$MFTMirr Cluster   : {}\nVolume Serial      : {:#018x}\n",
            total_sec, mft_lcn, mft_mirr, serial));
        let mft_off = (mft_lcn as usize).saturating_mul(bps as usize).saturating_mul(spc as usize);
        if mft_off + 4 <= raw.len() {
            let magic = String::from_utf8_lossy(&raw[mft_off..mft_off + 4]);
            out.push_str(&format!("$MFT Record 0 Magic: {:?}\n", magic));
        }
        return out;
    }

    // FAT16 / FAT32 BPB check
    if (raw[0] == 0xEB || raw[0] == 0xE9) && u16_le(raw, 11) >= 512 {
        let oem = String::from_utf8_lossy(&raw[3..11]).trim().to_string();
        let bps = u16_le(raw, 11) as usize;
        let spc = raw[13] as usize;
        let rsvd = u16_le(raw, 14) as usize;
        let fats = raw[16] as usize;
        let root_ents = u16_le(raw, 17) as usize;
        let fat_secs = u16_le(raw, 22) as usize;
        let fs_kind = if root_ents > 0 { "FAT16" } else { "FAT32" };
        out.push_str(&format!("Filesystem         : {} (OEM='{}')\n", fs_kind, oem));
        out.push_str(&format!("Geometry           : {} B/sec, {} sec/clus, {} reserved, {} FATs ({} sec/FAT)\n",
            bps, spc, rsvd, fats, fat_secs));

        if root_ents > 0 && bps >= 512 {
            let root_off = (rsvd + fats * fat_secs) * bps;
            let root_bytes = root_ents * 32;
            if root_off + root_bytes <= raw.len() {
                out.push_str("\nRoot Directory Entries (including deleted 0xE5):\n");
                for i in 0..root_ents {
                    let e = root_off + i * 32;
                    let first = raw[e];
                    if first == 0x00 {
                        break;
                    }
                    let attr = raw[e + 11];
                    if attr == 0x0F {
                        continue; // LFN
                    }
                    let is_vol = (attr & 0x08) != 0;
                    let is_deleted = first == 0xE5;
                    let mut name_raw = raw[e..e + 8].to_vec();
                    if is_deleted {
                        name_raw[0] = b'?';
                    }
                    let base = String::from_utf8_lossy(&name_raw).trim().to_string();
                    let ext = String::from_utf8_lossy(&raw[e + 8..e + 11]).trim().to_string();
                    let full = if ext.is_empty() { base } else { format!("{}.{}", base, ext) };
                    let clus = u16_le(raw, e + 26);
                    let fsz = u32_le(raw, e + 28);
                    let status = if is_vol {
                        "VOLUME"
                    } else if is_deleted {
                        "DELETED (0xE5)"
                    } else {
                        "ACTIVE"
                    };
                    out.push_str(&format!("  {:<14} {:<15} clus={:<4} size={} B\n", full, status, clus, fsz));
                }
            }
        }
    } else {
        out.push_str("Filesystem         : Unknown / Unrecognized raw partition\n");
    }

    out
}

/// Build a deterministic 32 KiB FAT16 disk image with an active file, a deleted `0xE5` entry,
/// and embedded PNG + PDF slack artifacts for forensic carving demos/tests.
pub fn build_sample_forensic_disk() -> Vec<u8> {
    let mut img = vec![0u8; 32 * 1024]; // 64 sectors * 512 B
    // BPB
    img[0..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    img[3..11].copy_from_slice(b"THZFOREN");
    img[11..13].copy_from_slice(&512u16.to_le_bytes()); // bytes/sec
    img[13] = 1; // sec/cluster
    img[14..16].copy_from_slice(&1u16.to_le_bytes()); // reserved sectors = 1
    img[16] = 2; // 2 FATs
    img[17..19].copy_from_slice(&16u16.to_le_bytes()); // 16 root entries (1 sector)
    img[19..21].copy_from_slice(&64u16.to_le_bytes()); // total sectors
    img[21] = 0xF8;
    img[22..24].copy_from_slice(&2u16.to_le_bytes()); // 2 sec/FAT
    img[510..512].copy_from_slice(&[0x55, 0xAA]);

    // Root directory starts at sector 1 + 2*2 = 5 (offset 2560)
    let root = 5 * 512;
    // Entry 0: Volume label
    img[root..root + 11].copy_from_slice(b"EVIDENCE   ");
    img[root + 11] = 0x08;
    // Entry 1: Active file SECRET.TXT (cluster 2, 42 bytes)
    let e1 = root + 32;
    img[e1..e1 + 11].copy_from_slice(b"SECRET  TXT");
    img[e1 + 11] = 0x20;
    img[e1 + 26..e1 + 28].copy_from_slice(&2u16.to_le_bytes());
    img[e1 + 28..e1 + 32].copy_from_slice(&42u32.to_le_bytes());
    // Entry 2: Deleted file (0xE5) _WIPED.LOG (cluster 3, 128 bytes)
    let e2 = root + 64;
    img[e2..e2 + 11].copy_from_slice(b"\xE5WIPED  LOG");
    img[e2 + 11] = 0x20;
    img[e2 + 26..e2 + 28].copy_from_slice(&3u16.to_le_bytes());
    img[e2 + 28..e2 + 32].copy_from_slice(&128u32.to_le_bytes());

    // Data area starts at sector 6 (offset 3072)
    let data0 = 6 * 512;
    img[data0..data0 + 42].copy_from_slice(b"THZ-BSD Forensic Evidence Sample Active!\n\0");

    // Embed minimal valid PNG in slack sector 10 (offset 5120)
    let png_off = 10 * 512;
    let png_blob = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x00IEND\xAE\x42\x60\x82";
    img[png_off..png_off + png_blob.len()].copy_from_slice(png_blob);

    // Embed minimal valid PDF in slack sector 14 (offset 7168)
    let pdf_off = 14 * 512;
    let pdf_blob = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n";
    img[pdf_off..pdf_off + pdf_blob.len()].copy_from_slice(pdf_blob);

    img
}
