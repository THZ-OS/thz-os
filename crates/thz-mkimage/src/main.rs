//! `thz-mkimage`: Pure-Rust UEFI ISO-9660 (El Torito) and GPT USB disk image builder.

mod fat16;
mod gpt;
mod iso9660;

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut efi_path: Option<PathBuf> = None;
    let mut cidata_dir: Option<PathBuf> = None;
    let mut out_file: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("dist");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--efi" if i + 1 < args.len() => {
                efi_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--cidata" if i + 1 < args.len() => {
                cidata_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out-dir" if i + 1 < args.len() => {
                out_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            _ => i += 1,
        }
    }

    if let Some(dir) = cidata_dir {
        let out = out_file.expect("usage: thz-mkimage --cidata <dir> --out <seed.iso>");
        let mut loaded = Vec::new();
        for ent in fs::read_dir(&dir).expect("failed to read --cidata directory") {
            let ent = ent.expect("dir entry error");
            let path = ent.path();
            if path.is_file() {
                let name = ent.file_name().to_string_lossy().to_string();
                let bytes = fs::read(&path).expect("failed to read cidata file");
                loaded.push((name, bytes));
            }
        }
        let refs: Vec<(&str, &[u8])> = loaded.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
        let iso = iso9660::build_data_iso("cidata", &refs);
        if let Some(p) = out.parent() {
            fs::create_dir_all(p).ok();
        }
        fs::write(&out, &iso).expect("failed to write cidata ISO");
        println!("Generated cidata ISO: {} ({} KB)", out.display(), iso.len() / 1024);
        return;
    }

    let efi_path = efi_path.expect("usage: thz-mkimage --efi <BOOTX64.EFI> [--out-dir <dir>]");
    let efi_bytes = fs::read(&efi_path).expect("failed to read EFI binary");

    fs::create_dir_all(&out_dir).expect("failed to create output directory");

    let esp = fat16::build_fat16_esp(&efi_bytes);
    let iso = iso9660::build_uefi_iso(&esp);
    let usb = gpt::build_gpt_usb_image(&esp);

    let iso_out = out_dir.join("thz-bsd-1.0-amd64.iso");
    let usb_out = out_dir.join("thz-bsd-1.0-amd64-usb.img");

    fs::write(&iso_out, &iso).expect("failed to write ISO image");
    fs::write(&usb_out, &usb).expect("failed to write USB image");

    println!(
        "Generated:\n  ISO: {} ({} KB)\n  USB: {} ({} KB)",
        iso_out.display(),
        iso.len() / 1024,
        usb_out.display(),
        usb.len() / 1024
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_fat16_iso_and_gpt() {
        let dummy_efi = vec![0x4D, 0x5A, 0x90, 0x00, 0x03, 0x00]; // MZ stub
        let esp = fat16::build_fat16_esp(&dummy_efi);
        assert_eq!(esp.len(), fat16::TOTAL_SECTORS * fat16::SECTOR_SIZE);
        assert_eq!(&esp[54..62], b"FAT16   ");
        assert_eq!(esp[510], 0x55);
        assert_eq!(esp[511], 0xAA);

        let iso = iso9660::build_uefi_iso(&esp);
        assert_eq!(&iso[16 * 2048 + 1..16 * 2048 + 6], b"CD001");
        assert_eq!(&iso[17 * 2048 + 7..17 * 2048 + 30], b"EL TORITO SPECIFICATION");
        // Verify El Torito Validation Entry 16-bit checksum == 0
        let cat = &iso[20 * 2048..20 * 2048 + 32];
        let mut sum = 0u16;
        for i in (0..32).step_by(2) {
            sum = sum.wrapping_add(u16::from_le_bytes([cat[i], cat[i + 1]]));
        }
        assert_eq!(sum, 0);
        assert_eq!(cat[1], 0xEF);

        let usb = gpt::build_gpt_usb_image(&esp);
        assert_eq!(usb[510], 0x55);
        assert_eq!(usb[511], 0xAA);
        assert_eq!(&usb[512..520], b"EFI PART");
    }
}
