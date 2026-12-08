#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod bench;
pub mod clean;
pub mod init;
pub mod manpages;
pub mod shell;
pub mod utils;

pub use init::run_init;
pub use shell::{AppLaunch, ShellAction, ShellExecResult, ShellSession};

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

    #[test]
    fn foreign_pkg_wine_and_wm_switch() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        run_init(&mut k);
        let mut sh = ShellSession::new();

        // Install .deb, .rpm, and Slackware .tar packages via thzpkg
        assert_eq!(sh.execute_line("thzpkg install hello-deb", &mut k).exit_code, 0);
        assert_eq!(sh.execute_line("thzpkg install hello-rpm", &mut k).exit_code, 0);
        assert_eq!(sh.execute_line("thzpkg install hello-slack", &mut k).exit_code, 0);

        let w = sh.execute_line("wine /home/root/.wine/drive_c/windows/system32/hello.exe", &mut k);
        assert_eq!(w.exit_code, 0);
        assert!(w.output.contains("KERNEL32.dll"));
        assert!(w.output.contains("THZ-BSD Wine"));

        let wm = sh.execute_line("thz-wm i3", &mut k);
        assert_eq!(wm.exit_code, 0);
        assert_eq!(k.vfs.read_file("/etc/thz-wm.conf").unwrap(), b"i3\n");

        k.active_vt = 0;
        let sx = sh.execute_line("startx", &mut k);
        assert_eq!(sx.exit_code, 0);
        assert_eq!(sx.action, Some(ShellAction::StartWayland));

        let tri = sh.execute_line("forensics", &mut k);
        assert_eq!(tri.exit_code, 0);
        assert!(tri.output.contains("Digital Forensics"));
        assert!(sh.execute_line("forensic-triage", &mut k).exit_code == 0);

        // Verify thz-desktop package was bootstrapped with real files & configs
        assert!(k.vfs.stat("/etc/xdg/thz-desktop/panel.conf").is_ok());
        assert!(k.vfs.stat("/usr/local/share/wayland-sessions/thz-desktop.desktop").is_ok());

        let files_cmd = sh.execute_line("thz-files /etc", &mut k);
        assert_eq!(files_cmd.exit_code, 0);
        assert!(matches!(files_cmd.action, Some(ShellAction::LaunchApp(_))));

        let bench_cli = sh.execute_line("thz-bench", &mut k);
        assert_eq!(bench_cli.exit_code, 0);
        assert!(bench_cli.output.contains("CPU Integer ALU"));
        assert!(bench_cli.output.contains("RAM Bandwidth"));
        assert!(bench_cli.output.contains("Crypto SHA256+ARX"));
        assert!(bench_cli.output.contains("VFS Storage I/O"));

        let bench_gui = sh.execute_line("thz-bench gui", &mut k);
        assert_eq!(bench_gui.exit_code, 0);
        assert_eq!(bench_gui.action, Some(ShellAction::LaunchApp(AppLaunch::Bench)));

        // Verify THZ-LANG, RE, Forensics v2, CpuGuardian, thz-clean, and ESC/POS
        let thz_res = sh.execute_line("thz run /home/root/auditoria.thz", &mut k);
        assert_eq!(thz_res.exit_code, 0);
        assert!(thz_res.output.contains("[THZ-LANG] SHA256="));

        let re_res = sh.execute_line("thz-re info /usr/share/samples/probe.elf", &mut k);
        assert_eq!(re_res.exit_code, 0);
        assert!(re_res.output.contains("ELF64"));

        let carve_res = sh.execute_line("thz-carve /usr/share/forensics/evidence_disk.img /tmp/carved", &mut k);
        assert_eq!(carve_res.exit_code, 0);
        assert!(carve_res.output.contains("png"));

        let custody_res = sh.execute_line("thz-custody collect /etc/rc -o /tmp/custody.md", &mut k);
        assert_eq!(custody_res.exit_code, 0);
        assert!(custody_res.output.contains("Merkle:"));
        let verify_res = sh.execute_line("thz-custody verify /tmp/custody.md", &mut k);
        assert_eq!(verify_res.exit_code, 0);

        let cg_brk = sh.execute_line("cpuguardian brake", &mut k);
        assert_eq!(cg_brk.exit_code, 0);
        assert!(k.guardian.brake_active);
        let cg_rel = sh.execute_line("cpuguardian release", &mut k);
        assert_eq!(cg_rel.exit_code, 0);
        assert!(!k.guardian.brake_active);

        let clean_res = sh.execute_line("thz-clean", &mut k);
        assert_eq!(clean_res.exit_code, 0);

        let pos_res = sh.execute_line("thz-escpos test --uart", &mut k);
        assert_eq!(pos_res.exit_code, 0);
        assert!(!k.serial_out.is_empty());
    }
}
