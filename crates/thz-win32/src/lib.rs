#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod pe;
pub mod wine;

pub use pe::{build_sample_pe32_hello, parse_pe, PeError, PeImage, PeMachine};
pub use wine::{init_wine_prefix, inspect_pe, run_pe, WINE_PREFIX};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sample_pe32_and_rejects_invalid() {
        let exe = build_sample_pe32_hello();
        let pe = parse_pe(&exe).unwrap();
        assert_eq!(pe.machine, PeMachine::I386);
        assert!(!pe.is_pe64);
        assert_eq!(pe.subsystem, 3);
        assert_eq!(pe.entry_point_rva, 0x1000);
        assert_eq!(pe.imported_dlls, alloc::vec!["KERNEL32.dll"]);

        assert_eq!(parse_pe(b"NOT_AN_EXE"), Err(PeError::NotDosMz));
    }
}
