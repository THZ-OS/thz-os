#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod carve;
pub mod custody;
pub mod disk;
pub mod sha256;
pub mod tools;

pub use carve::{carve_bytes, carve_to_vfs, CarvedFile};
pub use custody::{
    compute_merkle_root, generate_custody_markdown, verify_custody_markdown, CustodyEntry,
    CustodyVerifyResult,
};
pub use disk::{build_sample_forensic_disk, inspect_disk_image};
pub use sha256::{sha256, sha256_hex};
pub use tools::{base64_decode, base64_encode, extract_strings, forensic_triage, hexdump};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nist_sha256_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn base64_hexdump_and_strings() {
        let enc = base64_encode(b"THZ-BSD");
        assert_eq!(enc, "VEhaLUJTRA==");
        assert_eq!(base64_decode(&enc).unwrap(), b"THZ-BSD");

        let dump = hexdump(b"MZ\x90\x00KERNEL32.dll", 64);
        assert!(dump.contains("KERNEL32.dll"));

        let strs = extract_strings(b"\x00\x01hello\x00world\x02", 4);
        assert_eq!(strs, alloc::vec!["hello", "world"]);
    }

    #[test]
    fn carves_artifacts_inspects_disk_and_verifies_custody() {
        let img = build_sample_forensic_disk();
        let disk_rep = inspect_disk_image(&img);
        assert!(disk_rep.contains("FAT16"));
        assert!(disk_rep.contains("DELETED (0xE5)"));
        assert!(disk_rep.contains("SECRET.TXT"));

        let carved = carve_bytes(&img);
        assert!(carved.iter().any(|c| c.ext == "png"));
        assert!(carved.iter().any(|c| c.ext == "pdf"));

        // NTFS boot sector check
        let mut ntfs = alloc::vec![0u8; 512];
        ntfs[3..11].copy_from_slice(b"NTFS    ");
        ntfs[11..13].copy_from_slice(&512u16.to_le_bytes());
        ntfs[13] = 8;
        ntfs[0x28..0x30].copy_from_slice(&1024u64.to_le_bytes());
        ntfs[0x30..0x38].copy_from_slice(&4u64.to_le_bytes());
        let ntfs_rep = inspect_disk_image(&ntfs);
        assert!(ntfs_rep.contains("NTFS"));
        assert!(ntfs_rep.contains("$MFT Cluster       : 4"));

        let mut k = thz_kernel::Kernel::boot(thz_abi::BootInfo::default(), 1000.0);
        let (md, merkle, count) =
            generate_custody_markdown(&k, &[alloc::string::String::from("/etc/rc")], "CASE-01").unwrap();
        assert_eq!(count, 1);
        let ver_ok = verify_custody_markdown(&k.vfs, &md);
        assert_eq!(ver_ok.intact, 1);
        assert_eq!(ver_ok.expected_merkle, merkle);
        assert_eq!(ver_ok.actual_merkle, merkle);

        // Tamper /etc/rc -> must detect modification
        k.vfs.write_file("/etc/rc", b"# tampered\n", 0o644, 2000).unwrap();
        let ver_bad = verify_custody_markdown(&k.vfs, &md);
        assert_eq!(ver_bad.modified, alloc::vec!["/etc/rc"]);
        assert_ne!(ver_bad.actual_merkle, merkle);
    }
}
