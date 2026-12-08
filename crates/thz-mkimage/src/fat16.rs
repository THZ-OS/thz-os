//! Pure-Rust FAT16 EFI System Partition (ESP) image builder.
//! Generates an 8 MiB FAT16 image (`16384` sectors x `512` B, `1` sec/cluster)
//! containing `/EFI/BOOT/BOOTX64.EFI` and `/README.TXT`.

pub const SECTOR_SIZE: usize = 512;
pub const TOTAL_SECTORS: usize = 16384; // 8 MiB (16,220+ clusters -> strictly FAT16)
pub const RESERVED_SECTORS: usize = 1;
pub const NUM_FATS: usize = 2;
pub const ROOT_ENTRIES: usize = 512;
pub const ROOT_DIR_SECTORS: usize = (ROOT_ENTRIES * 32) / SECTOR_SIZE; // 32
pub const SECTORS_PER_FAT: usize = 64; // 64*512/2 = 16384 FAT16 entries

pub fn build_fat16_esp(bootx64_efi: &[u8]) -> Vec<u8> {
    let mut img = vec![0u8; TOTAL_SECTORS * SECTOR_SIZE];

    // 1. Boot sector (BPB)
    {
        let bpb = &mut img[0..SECTOR_SIZE];
        bpb[0..3].copy_from_slice(&[0xEB, 0x3C, 0x90]); // JMP short + NOP
        bpb[3..11].copy_from_slice(b"THZBSD  ");
        bpb[11..13].copy_from_slice(&(SECTOR_SIZE as u16).to_le_bytes());
        bpb[13] = 1; // Sectors per cluster
        bpb[14..16].copy_from_slice(&(RESERVED_SECTORS as u16).to_le_bytes());
        bpb[16] = NUM_FATS as u8;
        bpb[17..19].copy_from_slice(&(ROOT_ENTRIES as u16).to_le_bytes());
        bpb[19..21].copy_from_slice(&(TOTAL_SECTORS as u16).to_le_bytes());
        bpb[21] = 0xF8; // Media descriptor (fixed/ESP)
        bpb[22..24].copy_from_slice(&(SECTORS_PER_FAT as u16).to_le_bytes());
        bpb[24..26].copy_from_slice(&63u16.to_le_bytes());
        bpb[26..28].copy_from_slice(&255u16.to_le_bytes());
        bpb[36] = 0x80; // Drive number
        bpb[38] = 0x29; // Extended boot signature
        bpb[39..43].copy_from_slice(&0x5448_5A31u32.to_le_bytes()); // Volume ID
        bpb[43..54].copy_from_slice(b"THZBSD_ESP ");
        bpb[54..62].copy_from_slice(b"FAT16   ");
        bpb[510] = 0x55;
        bpb[511] = 0xAA;
    }

    let fat1_off = RESERVED_SECTORS * SECTOR_SIZE;
    let fat2_off = fat1_off + SECTORS_PER_FAT * SECTOR_SIZE;
    let root_off = fat2_off + SECTORS_PER_FAT * SECTOR_SIZE;
    let data_off = root_off + ROOT_DIR_SECTORS * SECTOR_SIZE;

    // Initialize FAT[0] & FAT[1]
    set_fat16(&mut img, fat1_off, 0, 0xFFF8);
    set_fat16(&mut img, fat1_off, 1, 0xFFFF);

    let mut next_cluster: u16 = 2;

    // Cluster 2: /EFI directory
    let efi_dir_cluster = next_cluster;
    set_fat16(&mut img, fat1_off, efi_dir_cluster, 0xFFFF);
    next_cluster += 1;

    // Cluster 3: /EFI/BOOT directory
    let boot_dir_cluster = next_cluster;
    set_fat16(&mut img, fat1_off, boot_dir_cluster, 0xFFFF);
    next_cluster += 1;

    // Cluster 4..: /EFI/BOOT/BOOTX64.EFI
    let (efi_file_cluster, _) =
        write_clusters(&mut img, fat1_off, data_off, &mut next_cluster, bootx64_efi);

    // /README.TXT
    let readme = b"THZ-BSD 1.0-RELEASE (amd64) UEFI Boot Image\r\nhttps://github.com/THZ-TinyOS\r\n";
    let (readme_cluster, _) =
        write_clusters(&mut img, fat1_off, data_off, &mut next_cluster, readme);

    // Populate /EFI/BOOT directory cluster
    let boot_dir_off = data_off + (boot_dir_cluster as usize - 2) * SECTOR_SIZE;
    write_dir_entry(&mut img[boot_dir_off..], b".          ", 0x10, boot_dir_cluster, 0);
    write_dir_entry(&mut img[boot_dir_off + 32..], b"..         ", 0x10, efi_dir_cluster, 0);
    write_dir_entry(
        &mut img[boot_dir_off + 64..],
        b"BOOTX64 EFI",
        0x20,
        efi_file_cluster,
        bootx64_efi.len() as u32,
    );

    // Populate /EFI directory cluster
    let efi_dir_off = data_off + (efi_dir_cluster as usize - 2) * SECTOR_SIZE;
    write_dir_entry(&mut img[efi_dir_off..], b".          ", 0x10, efi_dir_cluster, 0);
    write_dir_entry(&mut img[efi_dir_off + 32..], b"..         ", 0x10, 0, 0);
    write_dir_entry(&mut img[efi_dir_off + 64..], b"BOOT       ", 0x10, boot_dir_cluster, 0);

    // Populate Root Directory
    write_dir_entry(&mut img[root_off..], b"THZBSD_ESP ", 0x08, 0, 0); // Volume label
    write_dir_entry(&mut img[root_off + 32..], b"EFI        ", 0x10, efi_dir_cluster, 0);
    write_dir_entry(
        &mut img[root_off + 64..],
        b"README  TXT",
        0x20,
        readme_cluster,
        readme.len() as u32,
    );

    // Mirror FAT1 -> FAT2
    let fat_bytes = SECTORS_PER_FAT * SECTOR_SIZE;
    let (left, right) = img.split_at_mut(fat2_off);
    right[..fat_bytes].copy_from_slice(&left[fat1_off..fat1_off + fat_bytes]);

    img
}

fn write_clusters(
    img: &mut [u8],
    fat1_off: usize,
    data_off: usize,
    next_cluster: &mut u16,
    data: &[u8],
) -> (u16, usize) {
    let clusters_needed = (data.len().max(1) + SECTOR_SIZE - 1) / SECTOR_SIZE;
    let start_cluster = *next_cluster;
    for i in 0..clusters_needed {
        let c = start_cluster + i as u16;
        let next = if i + 1 == clusters_needed {
            0xFFFF
        } else {
            c + 1
        };
        set_fat16(img, fat1_off, c, next);
        let dst = data_off + ((c as usize - 2) * SECTOR_SIZE);
        let src_start = i * SECTOR_SIZE;
        let src_end = (src_start + SECTOR_SIZE).min(data.len());
        if src_start < src_end {
            img[dst..dst + (src_end - src_start)].copy_from_slice(&data[src_start..src_end]);
        }
    }
    *next_cluster += clusters_needed as u16;
    (start_cluster, clusters_needed)
}

fn set_fat16(img: &mut [u8], fat_off: usize, cluster: u16, val: u16) {
    let off = fat_off + (cluster as usize) * 2;
    img[off..off + 2].copy_from_slice(&val.to_le_bytes());
}

fn write_dir_entry(slot: &mut [u8], name83: &[u8; 11], attr: u8, cluster: u16, size: u32) {
    slot[0..11].copy_from_slice(name83);
    slot[11] = attr;
    slot[26..28].copy_from_slice(&cluster.to_le_bytes());
    slot[28..32].copy_from_slice(&size.to_le_bytes());
}
