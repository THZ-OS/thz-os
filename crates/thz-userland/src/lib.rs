#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod init;
pub mod manpages;
pub mod shell;
pub mod utils;

pub use init::run_init;
pub use shell::{ShellAction, ShellExecResult, ShellSession};

#[cfg(test)]
mod tests {
    use super::*;
    use thz_abi::BootInfo;
    use thz_kernel::Kernel;

    #[test]
    fn shell_pipes_redirection_and_builtins() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        let mut sh = ShellSession::new();

        let r1 = sh.execute_line("echo \"hello bsd\" > /home/root/out.txt", &mut k);
        assert_eq!(r1.exit_code, 0);

        let r2 = sh.execute_line("cat /home/root/out.txt | grep bsd", &mut k);
        assert_eq!(r2.exit_code, 0);
        assert_eq!(r2.output.trim(), "hello bsd");

        let r3 = sh.execute_line("uname -s && sysctl kern.ostype", &mut k);
        assert_eq!(r3.exit_code, 0);
        assert!(r3.output.contains("THZ-BSD"));
    }

    #[test]
    fn thzpkg_cli_install_run_and_remove() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        run_init(&mut k);
        let mut sh = ShellSession::new();

        let r_inst = sh.execute_line("thzpkg install sysaudit", &mut k);
        assert_eq!(r_inst.exit_code, 0);
        assert!(r_inst.output.contains("bsd-fetch-1.0.0"));
        assert!(r_inst.output.contains("sysaudit-1.0.0"));

        // Execute installed package command directly via $PATH
        let r_run = sh.execute_line("sysaudit", &mut k);
        assert_eq!(r_run.exit_code, 0);
        assert!(r_run.output.contains("THZ-BSD System Audit"));
        assert!(r_run.output.contains("Mounted Filesystems"));

        // Reverse-dependency check blocks removing bsd-fetch
        let r_block = sh.execute_line("thzpkg remove bsd-fetch", &mut k);
        assert_ne!(r_block.exit_code, 0);

        assert_eq!(sh.execute_line("thzpkg remove sysaudit", &mut k).exit_code, 0);
        assert_eq!(sh.execute_line("thzpkg remove bsd-fetch", &mut k).exit_code, 0);
    }
}
