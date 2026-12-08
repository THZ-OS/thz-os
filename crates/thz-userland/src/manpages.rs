//! Built-in BSD manual pages (`man <topic>`).

pub fn get_manpage(topic: &str) -> Option<&'static str> {
    match topic {
        "thz-bsd" | "intro" => Some(
            "THZ-BSD(7)             Miscellaneous Information Manual             THZ-BSD(7)\n\n\
             NAME\n    thz-bsd - WebAssembly BSD-inspired operating system\n\n\
             DESCRIPTION\n\
                 THZ-BSD is a pure-Rust operating system compiled directly to\n\
                 wasm32-unknown-unknown. It provides a stage-2 loader(8), kernel,\n\
                 hier(7) VFS, sysctl(8) MIB, vt(4) consoles, POSIX sh(1), and a\n\
                 software Wayland compositor with native wl_shm clients.\n\n\
             SEE ALSO\n    loader(8), sh(1), sysctl(8), wayland(7), vt(4), hier(7)\n",
        ),
        "sh" => Some(
            "SH(1)                   General Commands Manual                   SH(1)\n\n\
             NAME\n    sh - THZ-BSD POSIX command interpreter\n\n\
             FEATURES\n\
                 * Pipelines: cmd1 | cmd2 | cmd3\n\
                 * Redirections: >, >>, <\n\
                 * Chaining: cmd1 ; cmd2, cmd1 && cmd2\n\
                 * Quoting: 'single', \"double\", $VAR, $? expansion\n",
        ),
        "sysctl" => Some(
            "SYSCTL(8)               System Manager's Manual               SYSCTL(8)\n\n\
             SYNOPSIS\n    sysctl [-a] [name[=value] ...]\n\n\
             DESCRIPTION\n\
                 The sysctl utility retrieves kernel state and allows processes with\n\
                 appropriate privilege to set kernel state (e.g. kern.hostname).\n",
        ),
        "wayland" => Some(
            "WAYLAND(7)             Miscellaneous Information Manual             WAYLAND(7)\n\n\
             DESCRIPTION\n\
                 THZ-BSD runs a software Wayland compositor on ttyv3 (VT4). Clients\n\
                 allocate wl_shm_pool RGBA32 buffers and commit wl_surface updates.\n\n\
             CLIENTS\n\
                 thz-term     VT100 terminal emulator bound to /bin/sh\n\
                 thz-files    VFS graphical file manager\n\
                 thz-edit     Graphical text editor\n\
                 thz-sysmon   Live kernel & sysctl system monitor\n\
                 thz-bench    CPU, RAM, Crypto (SHA-256+ARX) & VFS I/O benchmark\n",
        ),
        "hier" => Some(
            "HIER(7)                Miscellaneous Information Manual                HIER(7)\n\n\
             DESCRIPTION\n\
                 /boot   Stage-2 loader(8) configuration and kernel\n\
                 /dev    devfs device nodes (null, zero, random, ttyv0..3, fb0)\n\
                 /etc    System configuration (rc, rc.conf, fstab, passwd, motd)\n\
                 /home   User home directories (/home/root)\n\
                 /proc   procfs dynamic kernel/process information\n\
                 /var    Logs (/var/log/dmesg) and runtime files\n",
        ),
        "vt" => Some(
            "VT(4)                   Kernel Interfaces Manual                   VT(4)\n\n\
             DESCRIPTION\n\
                 THZ-BSD provides 4 virtual terminals (/dev/ttyv0 through /dev/ttyv3).\n\
                 Use Alt+F1..F4 or the VMM toolbar to switch between text consoles and\n\
                 the Wayland graphical session on ttyv3.\n",
        ),
        "loader" => Some(
            "LOADER(8)               System Manager's Manual               LOADER(8)\n\n\
             DESCRIPTION\n\
                 The stage-2 bootstrap loader initializes the environment before\n\
                 starting /boot/kernel/kernel. Supports single-user (-s), verbose (-v),\n\
                 and interactive OK prompt.\n",
        ),
        "thzpkg" | "pkg" => Some(
            "THZPKG(8)               System Manager's Manual               THZPKG(8)\n\n\
             NAME\n    thzpkg - THZ-BSD native .thzpkg package manager\n\n\
             SYNOPSIS\n\
                 thzpkg avail\n\
                 thzpkg search <query>\n\
                 thzpkg install <name|file.thzpkg>\n\
                 thzpkg remove <name> [--force]\n\
                 thzpkg list\n\
                 thzpkg info <name>\n\
                 thzpkg verify <name|file.thzpkg>\n\
                 thzpkg pack <dir> <out.thzpkg> <name> <version>\n\n\
             FILES\n\
                 /var/db/thzpkg/      Installed package metadata database\n\
                 /var/cache/thzpkg/   Local .thzpkg package repository & cache\n",
        ),
        "wine" | "winecfg" => Some(
            "WINE(1)                 General Commands Manual                 WINE(1)\n\n\
             NAME\n    wine - THZ-BSD Win32 PE32/PE32+ compatibility layer\n\n\
             SYNOPSIS\n    wine <program.exe> | wine --info <program.exe> | winecfg\n\n\
             DESCRIPTION\n\
                 Parses DOS MZ / PE32 / PE32+ headers, sections, and Win32 DLL\n\
                 import tables under /home/root/.wine/drive_c/.\n",
        ),
        "forensics" | "triage" => Some(
            "FORENSICS(8)            System Manager's Manual            FORENSICS(8)\n\n\
             NAME\n    forensics - THZ-BSD Blue/Red Team & digital forensics suite\n\n\
             COMMANDS\n\
                 sha256sum <file>        Compute FIPS 180-4 SHA-256 hash\n\
                 hexdump <file>          Canonical hex + ASCII dump\n\
                 strings <file>          Extract printable ASCII strings\n\
                 base64 [-d] <in>        Encode or decode Base64\n\
                 forensics               Full VFS/proc/hash triage report\n\
                 forensic-triage         Automated triage script\n\
                 sec-audit               Security & sysctl audit\n\
                 thz-carve <img> [dir]   Magic-byte file carving (PNG/JPEG/PDF/ZIP/PE/ELF)\n\
                 thz-disk <img>          Read-only MBR/GPT/FAT/NTFS forensic inspector\n\
                 thz-custody             SHA-256 Merkle chain-of-custody collect & verify\n",
        ),
        "re" | "thz-re" => Some(
            "THZ-RE(1)               General Commands Manual               THZ-RE(1)\n\n\
             NAME\n    thz-re - Reverse engineering & binary inspector (ELF/PE/WASM/XEX2)\n\n\
             SYNOPSIS\n\
                 thz-re gui [file]\n\
                 thz-re info <file>\n\
                 thz-re disasm <file> [max_insns]\n\
                 thz-re entropy <file>\n\
                 thz-re recomp <file> [out.rs]\n",
        ),
        "thz-lang" | "thz" => Some(
            "THZ(1)                  General Commands Manual                  THZ(1)\n\n\
             NAME\n    thz - Native THZ-LANG compiler & bytecode VM\n\n\
             SYNOPSIS\n\
                 thz run <file.thz>\n\
                 thz check <file.thz>\n\
                 thz disasm <file.thz>\n\
                 thz eval \"<code...>\"\n",
        ),
        "cpuguardian" | "thz-clean" => Some(
            "CPUGUARDIAN(8)          System Manager's Manual          CPUGUARDIAN(8)\n\n\
             NAME\n    cpuguardian, thz-clean - Kernel latency brake & VFS residue cleaner\n\n\
             SYNOPSIS\n\
                 cpuguardian [status|brake|release|budget <ms>]\n\
                 thz-clean [scan|--dry-run]\n",
        ),
        "escpos" | "thz-escpos" => Some(
            "THZ-ESCPOS(1)           General Commands Manual           THZ-ESCPOS(1)\n\n\
             NAME\n    thz-escpos - ESC/POS thermal receipt builder, UART emitter & previewer\n\n\
             SYNOPSIS\n\
                 thz-escpos gui\n\
                 thz-escpos test [--uart]\n\
                 thz-escpos custody [--uart]\n\
                 thz-escpos text \"<msg>\" [--uart]\n\
                 thz-escpos inspect [file]\n",
        ),
        _ => None,
    }
}
