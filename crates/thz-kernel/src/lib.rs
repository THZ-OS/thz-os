#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod fb;
pub mod font;
pub mod guardian;
pub mod kernel;
pub mod keymap;
pub mod proc;
pub mod sysctl;
pub mod vfs;
pub mod vt;

pub use fb::{Color, Framebuffer};
pub use guardian::CpuGuardian;
pub use kernel::Kernel;
pub use proc::{ProcState, Process, ProcessTable, Signal};
pub use sysctl::SysctlMib;
pub use vfs::{DirEntry, NodeKind, StatInfo, Vfs};
pub use vt::VtConsole;

#[cfg(test)]
mod tests {
    use super::*;
    use thz_abi::BootInfo;

    #[test]
    fn vfs_crud_and_snapshot_roundtrip() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        k.vfs
            .write_file("/home/root/test.txt", b"hello bsd", 0o644, 2000)
            .unwrap();
        assert_eq!(k.vfs.read_file("/home/root/test.txt").unwrap(), b"hello bsd");
        let snap = k.vfs.export_snapshot();

        let mut k2 = Kernel::boot(BootInfo::default(), 1000.0);
        let count = k2.vfs.import_snapshot(&snap, 3000).unwrap();
        assert!(count >= 1);
        assert_eq!(
            k2.vfs.read_file("/home/root/test.txt").unwrap(),
            b"hello bsd"
        );
    }

    #[test]
    fn sysctl_and_proc_operations() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        assert_eq!(k.sysctl.get("kern.ostype").unwrap(), "THZ-BSD");
        assert!(k.sysctl.set("kern.ostype", "Other").is_err());
        k.sysctl.set("kern.hostname", "dev.local").unwrap();
        assert_eq!(k.sysctl.get("kern.hostname").unwrap(), "dev.local");

        let pid = k.procs.spawn(1, "ttyv0", "sh", 256);
        assert!(k.procs.list().iter().any(|p| p.pid == pid));
        k.procs.kill(pid, Signal::SIGTERM).unwrap();
        assert!(!k.procs.list().iter().any(|p| p.pid == pid));
    }
}
