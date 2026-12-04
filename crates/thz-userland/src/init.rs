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

    // Idempotent first-boot bootstrap: seed RE, Forensics, THZ-LANG, and ESC/POS samples
    let _ = kernel.vfs.mkdir_p("/usr/share/samples", 0o755, ts);
    if kernel.vfs.stat("/usr/share/samples/probe.elf").is_err() {
        let _ = kernel.vfs.write_file(
            "/usr/share/samples/probe.elf",
            &thz_re::build_sample_elf64(),
            0o755,
            ts,
        );
    }
    if kernel.vfs.stat("/usr/share/samples/xenon_demo.xex").is_err() {
        let _ = kernel.vfs.write_file(
            "/usr/share/samples/xenon_demo.xex",
            &thz_re::build_sample_xex2(),
            0o644,
            ts,
        );
    }
    let _ = kernel.vfs.mkdir_p("/usr/share/forensics", 0o755, ts);
    if kernel.vfs.stat("/usr/share/forensics/evidence_disk.img").is_err() {
        let _ = kernel.vfs.write_file(
            "/usr/share/forensics/evidence_disk.img",
            &thz_forensics::build_sample_forensic_disk(),
            0o644,
            ts,
        );
    }
    if kernel.vfs.stat("/home/root/auditoria.thz").is_err() {
        let sample_thz = b"PROGRAMA AuditoriaSeguranca\n\n\
METADADOS_ARQUITETURA\n\
    DOMINIO: \"CyberSecurity\"\n\
    VERSAO: \"3.0.0\"\n\
FIM_METADADOS\n\n\
ESTRUTURA Alvo\n\
    caminho : TEXTO\n\
    sha256  : TEXTO\n\
FIM_ESTRUTURA\n\n\
REGRA_NEGOCIO TriagemSistema\n\
    IDENTIFICADOR_REGRA: \"BR-SEC-001\"\n\
    CONTRATO_ENTRADA\n\
        EXIGE limite > 0\n\
    FIM_CONTRATO_ENTRADA\n\
    OPERACAO Auditar(limite: INTEIRO32) : Alvo\n\
    INICIO\n\
        VARIAVEL arch : TEXTO <- CONFIG.obter(\"hw.machine\", \"amd64\")\n\
        VARIAVEL h : TEXTO <- SEGURANCA.sha256(\"THZ-BSD:\" + arch)\n\
        EXIBA \"[THZ-LANG] Arch=\" + arch + \" | Limit=\" + limite\n\
        EXIBA \"[THZ-LANG] SHA256=\" + h\n\
        RETORNE CRIAR Alvo(caminho: \"/etc/rc\", sha256: h)\n\
    FIM\n\
FIM_REGRA_NEGOCIO\n\n\
PROCEDIMENTO Principal()\n\
INICIO\n\
    VARIAVEL r : Alvo <- Auditar(1)\n\
    EXIBA \"Concluido: \" + r\n\
FIM\n\
FIM_PROGRAMA\n";
        let _ = kernel.vfs.write_file("/home/root/auditoria.thz", sample_thz, 0o644, ts);
    }
    let _ = kernel.vfs.mkdir_p("/usr/share/thz-lang/exemplos", 0o755, ts);
    if kernel.vfs.stat("/usr/share/thz-lang/exemplos/01_enxuta.thz").is_err() {
        let _ = kernel.vfs.write_file(
            "/usr/share/thz-lang/exemplos/01_enxuta.thz",
            b"programa OlaEnxuto:\n    funcao somar(a: INTEIRO32, b: INTEIRO32) -> INTEIRO32:\n        retorne a + b\n\n    procedimento Principal():\n        total := somar(19, 23)\n        exiba f\"Total={total}\"\n",
            0o644,
            ts,
        );
        let _ = kernel.vfs.write_file(
            "/usr/share/thz-lang/exemplos/02_decimal_ddd.thz",
            b"PROGRAMA DecimalDDD\nPROCEDIMENTO Principal()\nINICIO\n    VARIAVEL a : DECIMAL(10, 4) <- 0.1000\n    VARIAVEL b : DECIMAL(10, 4) <- 0.2000\n    EXIBA \"0.1 + 0.2 = \" + (a + b)\n    EXIBA \"1.005 -> \" + MATEMATICA.arredondar(1.005, 2)\n    EXIBA \"1.015 -> \" + MATEMATICA.arredondar(1.015, 2)\nFIM\nFIM_PROGRAMA\n",
            0o644,
            ts,
        );
        let _ = kernel.vfs.write_file(
            "/usr/share/thz-lang/exemplos/03_cobol_interop.thz",
            b"PROGRAMA CobolInterop\nBLOCO_COBOL\n    IDENTIFICATION DIVISION.\n    PROGRAM-ID. CALC-TARIFA.\n    DATA DIVISION.\n    LINKAGE SECTION.\n    01 LK-SALDO     PIC S9(11)V99 COMP-3.\n    01 LK-TARIFA    PIC S9(7)V99 COMP-3.\n    PROCEDURE DIVISION USING LK-SALDO LK-TARIFA.\n        IF LK-SALDO < 1000.00\n            MOVE 25.50 TO LK-TARIFA\n        ELSE\n            MOVE 10.00 TO LK-TARIFA\n        END-IF.\n        GOBACK.\nFIM_BLOCO_COBOL\nPROCEDIMENTO Principal()\nINICIO\n    VARIAVEL tarifa : DECIMAL(10, 2) <- 0.00\n    COBOL.CALC_TARIFA(850.00, tarifa)\n    EXIBA \"Tarifa=\" + tarifa\nFIM\nFIM_PROGRAMA\n",
            0o644,
            ts,
        );
    }
    let _ = kernel.vfs.mkdir_p("/var/spool/escpos", 0o755, ts);
    if kernel.vfs.stat("/var/spool/escpos/last.escpos").is_err() {
        let ticket = thz_escpos::build_selftest_ticket(
            &kernel.boot_info.arch,
            "1.0-RELEASE",
        );
        let _ = kernel.vfs.write_file("/var/spool/escpos/last.escpos", &ticket, 0o644, ts);
    }

    // Idempotent first-boot bootstrap: install THZ-Desktop, dev & forensics if missing
    let bootstrap_pkgs = [
        "thz-desktop",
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
        let _ = kernel.vfs.write_file("/etc/thz-wm.conf", b"desktop\n", 0o644, ts);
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
        kernel.procs.spawn(1, "?", "/sbin/cpuguardian", 256);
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
