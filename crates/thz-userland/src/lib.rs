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
}
