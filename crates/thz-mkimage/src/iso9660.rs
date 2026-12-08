//! Pure-Rust ISO-9660 + El Torito (UEFI No-Emulation) bootable `.iso` builder.

pub const ISO_SECTOR: usize = 2048;

pub fn build_uefi_iso(esp_fat16: &[u8]) -> Vec<u8> {
    assert!(esp_fat16.len() % ISO_SECTOR == 0);
    let esp_iso_sectors = esp_fat16.len() / ISO_SECTOR;
    let boot_catalog_lba: u32 = 20;
    let esp_lba: u32 = 21;
    let total_iso_sectors = (esp_lba as usize) + esp_iso_sectors;

    let mut iso = vec![0u8; total_iso_sectors * ISO_SECTOR];

    // LBA 16: Primary Volume Descriptor
    {
        let pvd = &mut iso[16 * ISO_SECTOR..17 * ISO_SECTOR];
        pvd[0] = 1; // Primary Volume Descriptor
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1; // Version
        write_str_padded(&mut pvd[8..40], b"THZBSD");
        write_str_padded(&mut pvd[40..72], b"THZBSD_LIVE");
        write_both_u32(&mut pvd[80..88], total_iso_sectors as u32);
        write_both_u16(&mut pvd[120..124], 1); // Volume Set Size
        write_both_u16(&mut pvd[124..128], 1); // Volume Sequence Number
        write_both_u16(&mut pvd[128..132], ISO_SECTOR as u16);

        // Root directory record at offset 156 (34 bytes)
        let root_rec = &mut pvd[156..190];
        write_iso_dir_record(root_rec, 19, ISO_SECTOR as u32, true, b"\x00");
        pvd[881] = 1; // File Structure Version
    }

    // LBA 17: El Torito Boot Record Volume Descriptor
    {
        let br = &mut iso[17 * ISO_SECTOR..18 * ISO_SECTOR];
        br[0] = 0; // Boot Record
        br[1..6].copy_from_slice(b"CD001");
        br[6] = 1;
        let spec = b"EL TORITO SPECIFICATION";
        br[7..7 + spec.len()].copy_from_slice(spec);
        br[71..75].copy_from_slice(&boot_catalog_lba.to_le_bytes());
    }

    // LBA 18: Volume Descriptor Set Terminator
    {
        let term = &mut iso[18 * ISO_SECTOR..19 * ISO_SECTOR];
        term[0] = 255;
        term[1..6].copy_from_slice(b"CD001");
        term[6] = 1;
    }

    // LBA 19: Root Directory
    {
        let dir = &mut iso[19 * ISO_SECTOR..20 * ISO_SECTOR];
        let mut off = 0usize;
        off += write_iso_dir_record(&mut dir[off..], 19, ISO_SECTOR as u32, true, b"\x00");
        off += write_iso_dir_record(&mut dir[off..], 19, ISO_SECTOR as u32, true, b"\x01");
        write_iso_dir_record(
            &mut dir[off..],
            esp_lba,
            esp_fat16.len() as u32,
            false,
            b"EFIBOOT.IMG;1",
        );
    }

    // LBA 20: El Torito Boot Catalog
    {
        let cat = &mut iso[boot_catalog_lba as usize * ISO_SECTOR..(boot_catalog_lba as usize + 1) * ISO_SECTOR];
        // Validation Entry (32 bytes)
        cat[0] = 0x01; // Header ID
        cat[1] = 0xEF; // Platform ID: EFI
        let id = b"THZ-BSD";
        cat[4..4 + id.len()].copy_from_slice(id);
        cat[30] = 0x55;
        cat[31] = 0xAA;
        let mut sum: u16 = 0;
        for i in (0..32).step_by(2) {
            if i == 28 {
                continue;
            }
            sum = sum.wrapping_add(u16::from_le_bytes([cat[i], cat[i + 1]]));
        }
        let cksum = 0u16.wrapping_sub(sum);
        cat[28..30].copy_from_slice(&cksum.to_le_bytes());

        // Initial / Default Entry (32 bytes)
        let ent = &mut cat[32..64];
        ent[0] = 0x88; // Bootable
        ent[1] = 0x00; // No Emulation
        let esp_512_sectors = (esp_fat16.len() / 512) as u16;
        ent[6..8].copy_from_slice(&esp_512_sectors.to_le_bytes());
        ent[8..12].copy_from_slice(&esp_lba.to_le_bytes());
    }

    // LBA 21..: Embedded FAT16 EFI System Partition
    let esp_off = esp_lba as usize * ISO_SECTOR;
    iso[esp_off..esp_off + esp_fat16.len()].copy_from_slice(esp_fat16);

    iso
}

/// Build a pure-Rust ISO-9660 data image with Volume ID `vol_id` (e.g. `cidata`)
/// containing flat files in the root directory.
pub fn build_data_iso(vol_id: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let root_lba: u32 = 18;
    let mut next_lba: u32 = 19;
    let mut placements = Vec::with_capacity(files.len());
    for (name, data) in files {
        let sectors = ((data.len() + ISO_SECTOR - 1) / ISO_SECTOR).max(1) as u32;
        placements.push((*name, *data, next_lba, sectors));
        next_lba += sectors;
    }
    let total_sectors = next_lba as usize;
    let mut iso = vec![0u8; total_sectors * ISO_SECTOR];

    // LBA 16: Primary Volume Descriptor
    {
        let pvd = &mut iso[16 * ISO_SECTOR..17 * ISO_SECTOR];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1;
        write_str_padded(&mut pvd[8..40], b"THZBSD");
        write_str_padded(&mut pvd[40..72], vol_id.as_bytes());
        write_both_u32(&mut pvd[80..88], total_sectors as u32);
        write_both_u16(&mut pvd[120..124], 1);
        write_both_u16(&mut pvd[124..128], 1);
        write_both_u16(&mut pvd[128..132], ISO_SECTOR as u16);
        let root_rec = &mut pvd[156..190];
        write_iso_dir_record(root_rec, root_lba, ISO_SECTOR as u32, true, b"\x00");
        pvd[881] = 1;
    }

    // LBA 17: Volume Descriptor Set Terminator
    {
        let term = &mut iso[17 * ISO_SECTOR..18 * ISO_SECTOR];
        term[0] = 255;
        term[1..6].copy_from_slice(b"CD001");
        term[6] = 1;
    }

    // LBA 18: Root Directory
    {
        let dir = &mut iso[root_lba as usize * ISO_SECTOR..(root_lba as usize + 1) * ISO_SECTOR];
        let mut off = 0usize;
        off += write_iso_dir_record(&mut dir[off..], root_lba, ISO_SECTOR as u32, true, b"\x00");
        off += write_iso_dir_record(&mut dir[off..], root_lba, ISO_SECTOR as u32, true, b"\x01");
        for (name, data, lba, _) in &placements {
            let iso_name = format!("{};1", name.to_ascii_uppercase());
            off += write_iso_dir_record(
                &mut dir[off..],
                *lba,
                data.len() as u32,
                false,
                iso_name.as_bytes(),
            );
        }
    }

    // File payloads
    for (_, data, lba, _) in placements {
        let start = lba as usize * ISO_SECTOR;
        iso[start..start + data.len()].copy_from_slice(data);
    }

    iso
}

fn write_str_padded(dst: &mut [u8], s: &[u8]) {
    dst.fill(b' ');
    let n = s.len().min(dst.len());
    dst[..n].copy_from_slice(&s[..n]);
}

fn write_both_u16(dst: &mut [u8], val: u16) {
    dst[0..2].copy_from_slice(&val.to_le_bytes());
    dst[2..4].copy_from_slice(&val.to_be_bytes());
}

fn write_both_u32(dst: &mut [u8], val: u32) {
    dst[0..4].copy_from_slice(&val.to_le_bytes());
    dst[4..8].copy_from_slice(&val.to_be_bytes());
}

fn write_iso_dir_record(dst: &mut [u8], lba: u32, size: u32, is_dir: bool, name: &[u8]) -> usize {
    let mut len = 33 + name.len();
    if len % 2 != 0 {
        len += 1;
    }
    dst[..len].fill(0);
    dst[0] = len as u8;
    write_both_u32(&mut dst[2..10], lba);
    write_both_u32(&mut dst[10..18], size);
    dst[18] = 126; // Year since 1900 (2026)
    dst[19] = 12;
    dst[20] = 2;
    dst[25] = if is_dir { 0x02 } else { 0x00 };
    write_both_u16(&mut dst[28..32], 1); // Volume sequence number
    dst[32] = name.len() as u8;
    dst[33..33 + name.len()].copy_from_slice(name);
    len
}
