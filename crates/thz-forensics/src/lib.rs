#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod sha256;
pub mod tools;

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
}
