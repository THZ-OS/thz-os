//! `/sbin/init`: runs `/etc/rc`, spawns core BSD daemons and virtual terminals.

use alloc::format;
use alloc::string::{String, ToString};
use thz_kernel::Kernel;

use crate::shell::ShellSession;

pub fn run_init(kernel: &mut Kernel) {
    let single_user = kernel.boot_info.single_user;
    kernel.log_dmesg("init: THZ-BSD /sbin/init started (PID 1)");
    let ts = kernel.epoch_secs() * 1000;
    let seeded = thz_pkg::seed_builtin_repo(&mut kernel.vfs, ts);
    kernel.log_dmesg(&format!(
        "thzpkg: seeded {} packages in {}",
        seeded,
        thz_pkg::PKG_CACHE_DIR
    ));
    thz_win32::init_wine_prefix(&mut kernel.vfs, ts);
    kernel.log_dmesg("wine0: initialized Win32 prefix at /home/root/.wine");

    // Idempotent first-boot bootstrap: install MATE, Fluxbox, dev & forensics if missing
    let bootstrap_pkgs = [
        "mate-desktop",
        "fluxbox",
        "bsd-fetch",
        "forensic-kit",
        "sec-audit",
        "dev-toolkit",
    ];
    let mut newly_installed = 0usize;
    for pkg_name in bootstrap_pkgs {
        if !thz_pkg::is_installed(&kernel.vfs, pkg_name) {
            if thz_pkg::install_from_repo(&mut kernel.vfs, pkg_name, ts).is_ok() {
                newly_installed += 1;
                kernel.log_dmesg(&format!("bootstrap: installed {}", pkg_name));
            }
        }
    }
    if kernel.vfs.stat("/etc/thz-wm.conf").is_err() {
        let _ = kernel.vfs.write_file("/etc/thz-wm.conf", b"mate\n", 0o644, ts);
    }
    let _ = kernel
        .vfs
        .write_file("/var/db/thzpkg/.bootstrapped", b"ok\n", 0o644, ts);
    if newly_installed > 0 {
        kernel.log_dmesg(&format!(
            "bootstrap: first-boot provisioning complete ({} packages installed)",
            newly_installed
        ));
    } else {
        kernel.log_dmesg("bootstrap: persistent state verified (all desktop/sec packages present)");
    }

    if single_user {
        kernel.vts[0].write_str("\x1b[1;33mTHZ-BSD Single-User Mode\x1b[0m\n");
        kernel.vts[0].write_str("Enter full pathname of shell or RETURN for /bin/sh:\n");
        kernel.procs.spawn(1, "ttyv0", "/bin/sh (single-user)", 256);
    } else {
        // Run /etc/rc
        let rc_script = kernel
            .vfs
            .read_file("/etc/rc")
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        let mut init_shell = ShellSession::new();
        let res = init_shell.execute_script(&rc_script, kernel);

        kernel.vts[0].write_str("\x1b[1;36mTHZ-BSD 1.0-RELEASE (ttyv0)\x1b[0m\n\n");
        for line in res.output.lines() {
            kernel.vts[0].write_str(line);
            kernel.vts[0].write_str("\n");
        }

        // Spawn standard BSD daemons
        kernel.procs.spawn(1, "?", "/usr/sbin/syslogd -s", 384);
        kernel.procs.spawn(1, "?", "/sbin/devd", 320);
        kernel.procs.spawn(1, "ttyv0", "/usr/libexec/getty Pc ttyv0", 256);
        kernel.procs.spawn(1, "ttyv1", "/usr/libexec/getty Pc ttyv1", 256);
        kernel.procs.spawn(1, "ttyv2", "dmesg -w", 192);

        if let Ok(motd) = kernel.vfs.read_file("/etc/motd") {
            let motd_str = String::from_utf8_lossy(&motd).to_string();
            kernel.vts[0].write_str("\n");
            kernel.vts[0].write_str(&motd_str);
            kernel.vts[1].write_str("\x1b[1;36mTHZ-BSD 1.0-RELEASE (ttyv1)\x1b[0m\n\n");
            kernel.vts[1].write_str(&motd_str);
        }

        // Mirror dmesg to ttyv2
        let dmesg_txt = kernel.dmesg_buf.join("\n") + "\n";
        kernel.vts[2].write_str("\x1b[1;32m--- Kernel dmesg console (ttyv2) ---\x1b[0m\n");
        kernel.vts[2].write_str(&dmesg_txt);

        // Start Wayland compositor process on ttyv3 (VT4)
        kernel.procs.spawn(1, "ttyv3", "/usr/local/bin/thz-wayland", 8192);
        kernel.wayland_active = true;
        kernel.active_vt = 3; // Boot directly into Wayland desktop on VT4
        kernel.log_dmesg("wayland0: <THZ-Wayland Software Compositor> active on ttyv3 (VT4)");
    }

    kernel.sync_dynamic_proc_and_sysctl();
}
