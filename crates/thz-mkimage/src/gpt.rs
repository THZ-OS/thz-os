//! Pure-Rust GPT-partitioned raw USB/disk image builder with IEEE CRC32.

use crate::fat16::SECTOR_SIZE;

/// EFI System Partition Type GUID: C12A7328-F81F-11D2-BA4B-00A0C93EC93B (mixed-endian)
const ESP_TYPE_GUID: [u8; 16] = [
    0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9,
    0x3B,
];

const DISK_GUID: [u8; 16] = [
    0x54, 0x48, 0x5A, 0x42, 0x53, 0x44, 0x00, 0x01, 0x80, 0x00, 0x54, 0x48, 0x5A, 0x42, 0x53,
    0x44,
];

const PART_GUID: [u8; 16] = [
    0x54, 0x48, 0x5A, 0x50, 0x41, 0x52, 0x00, 0x02, 0x90, 0x00, 0x45, 0x46, 0x49, 0x50, 0x41,
    0x52,
];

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

pub fn build_gpt_usb_image(esp_fat16: &[u8]) -> Vec<u8> {
    let esp_sectors = (esp_fat16.len() / SECTOR_SIZE) as u64;
    let first_usable_lba: u64 = 34;
    let esp_start_lba: u64 = 34;
    let esp_end_lba: u64 = esp_start_lba + esp_sectors - 1;
    let backup_entries_lba: u64 = esp_end_lba + 1;
    let backup_header_lba: u64 = backup_entries_lba + 32;
    let total_sectors = (backup_header_lba + 1) as usize;

    let mut img = vec![0u8; total_sectors * SECTOR_SIZE];

    // LBA 0: Protective MBR (0xEE)
    {
        let mbr = &mut img[0..SECTOR_SIZE];
        let part = &mut mbr[446..462];
        part[0] = 0x00;
        part[1..4].copy_from_slice(&[0x00, 0x02, 0x00]);
        part[4] = 0xEE; // GPT Protective
        part[5..8].copy_from_slice(&[0xFF, 0xFF, 0xFF]);
        part[8..12].copy_from_slice(&1u32.to_le_bytes());
        let lba_count = (total_sectors as u32).saturating_sub(1);
        part[12..16].copy_from_slice(&lba_count.to_le_bytes());
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
    }

    // Build 128 x 128-byte Partition Entries (16384 bytes = 32 sectors)
    let mut entries = vec![0u8; 128 * 128];
    {
        let e0 = &mut entries[0..128];
        e0[0..16].copy_from_slice(&ESP_TYPE_GUID);
        e0[16..32].copy_from_slice(&PART_GUID);
        e0[32..40].copy_from_slice(&esp_start_lba.to_le_bytes());
        e0[40..48].copy_from_slice(&esp_end_lba.to_le_bytes());
        let name_utf16: [u16; 11] = [
            b'T' as u16, b'H' as u16, b'Z' as u16, b'-' as u16, b'B' as u16, b'S' as u16,
            b'D' as u16, b' ' as u16, b'E' as u16, b'F' as u16, b'I' as u16,
        ];
        for (i, ch) in name_utf16.iter().enumerate() {
            e0[56 + i * 2..58 + i * 2].copy_from_slice(&ch.to_le_bytes());
        }
    }
    let entries_crc = crc32(&entries);

    // Copy entries to LBA 2 and backup LBA
    img[2 * SECTOR_SIZE..2 * SECTOR_SIZE + entries.len()].copy_from_slice(&entries);
    let b_ent_off = backup_entries_lba as usize * SECTOR_SIZE;
    img[b_ent_off..b_ent_off + entries.len()].copy_from_slice(&entries);

    // Copy ESP payload
    let esp_off = esp_start_lba as usize * SECTOR_SIZE;
    img[esp_off..esp_off + esp_fat16.len()].copy_from_slice(esp_fat16);

    // Write Primary GPT Header (LBA 1) & Backup GPT Header
    write_gpt_header(
        &mut img[SECTOR_SIZE..2 * SECTOR_SIZE],
        1,
        backup_header_lba,
        first_usable_lba,
        esp_end_lba,
        2,
        entries_crc,
    );
    let bh_off = backup_header_lba as usize * SECTOR_SIZE;
    write_gpt_header(
        &mut img[bh_off..bh_off + SECTOR_SIZE],
        backup_header_lba,
        1,
        first_usable_lba,
        esp_end_lba,
        backup_entries_lba,
        entries_crc,
    );

    img
}

fn write_gpt_header(
    hdr: &mut [u8],
    my_lba: u64,
    alt_lba: u64,
    first_usable: u64,
    last_usable: u64,
    part_entry_lba: u64,
    entries_crc: u32,
) {
    hdr[0..8].copy_from_slice(b"EFI PART");
    hdr[8..12].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    hdr[12..16].copy_from_slice(&92u32.to_le_bytes());
    hdr[24..32].copy_from_slice(&my_lba.to_le_bytes());
    hdr[32..40].copy_from_slice(&alt_lba.to_le_bytes());
    hdr[40..48].copy_from_slice(&first_usable.to_le_bytes());
    hdr[48..56].copy_from_slice(&last_usable.to_le_bytes());
    hdr[56..72].copy_from_slice(&DISK_GUID);
    hdr[72..80].copy_from_slice(&part_entry_lba.to_le_bytes());
    hdr[80..84].copy_from_slice(&128u32.to_le_bytes());
    hdr[84..88].copy_from_slice(&128u32.to_le_bytes());
    hdr[88..92].copy_from_slice(&entries_crc.to_le_bytes());

    let h_crc = crc32(&hdr[0..92]);
    hdr[16..20].copy_from_slice(&h_crc.to_le_bytes());
}
