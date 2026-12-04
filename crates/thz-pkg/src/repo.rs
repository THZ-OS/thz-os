//! Built-in local `.thzpkg` repository seeded into `/var/cache/thzpkg/`.

use alloc::format;
use alloc::string::ToString;
use alloc::vec;
use thz_kernel::Vfs;

use crate::format::{PkgFile, PkgManifest, ThzPkg};
use crate::manager::PKG_CACHE_DIR;
use crate::ports::{
    encode_source_bundle, ThzBuildRecipe, PKG_PORTS_DIR, PKG_SRC_CACHE_DIR,
};

pub fn seed_builtin_repo(vfs: &mut Vfs, now_ms: u64) -> usize {
    let _ = vfs.mkdir_p(PKG_CACHE_DIR, 0o755, now_ms);
    let _ = vfs.mkdir_p(PKG_SRC_CACHE_DIR, 0o755, now_ms);
    let _ = vfs.mkdir_p(PKG_PORTS_DIR, 0o755, now_ms);

    let packages = vec![
        ThzPkg {
            manifest: PkgManifest {
                name: "bsd-fetch".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "THZ-BSD system information fetcher (like neofetch)".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![PkgFile {
                path: "/usr/local/bin/bsdfetch".into(),
                mode: 0o755,
                data: b"#!/bin/sh\necho \"   ,        ,    THZ-BSD 1.0-RELEASE\"\necho \"  /(        )\\`   -------------------\"\necho \"  \\ \\___   / |   OS: `uname -s`\"\necho \"  /- _  `-/  '   Arch: `uname -m`\"\necho \" (/\\/ \\ \\   /\\   Host: `hostname`\"\nuname -a\nuptime\n".to_vec(),
            }],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "fortune-bsd".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Classic BSD fortune cookies & UNIX wisdom".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![
                PkgFile {
                    path: "/usr/local/bin/fortune".into(),
                    mode: 0o755,
                    data: b"#!/bin/sh\ncat /usr/share/games/fortune/bsd.txt\n".to_vec(),
                },
                PkgFile {
                    path: "/usr/share/games/fortune/bsd.txt".into(),
                    mode: 0o644,
                    data: b"UNIX is simple. It just takes a genius to understand its simplicity. -- Dennis Ritchie\n".to_vec(),
                },
            ],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "thz-bench".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Quick VFS and sysctl kernel benchmark utility".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![PkgFile {
                path: "/usr/local/bin/thz-bench".into(),
                mode: 0o755,
                data: b"#!/bin/sh\necho \"=== THZ-BSD Kernel Benchmark ===\"\necho \"1. Testing VFS write/read...\"\necho \"bench_data_12345\" > /tmp/bench.tmp\ncat /tmp/bench.tmp\nrm /tmp/bench.tmp\necho \"2. Reading procfs & sysctl...\"\nsysctl kern.nproc vm.stats.used_kb\necho \"Benchmark complete.\"\n".to_vec(),
            }],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "sysaudit".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "System audit report (depends on bsd-fetch)".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec!["bsd-fetch".to_string()],
            },
            files: vec![PkgFile {
                path: "/usr/local/bin/sysaudit".into(),
                mode: 0o755,
                data: b"#!/bin/sh\necho \"=== THZ-BSD System Audit ===\"\nbsdfetch\necho \"--- Mounted Filesystems ---\"\ndf\necho \"--- Running Processes ---\"\nps\n".to_vec(),
            }],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "hello-dev".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Sample Hello World developer package for THZ-BSD".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![
                PkgFile {
                    path: "/usr/local/bin/hello".into(),
                    mode: 0o755,
                    data: b"#!/bin/sh\necho \"Hello from THZ-BSD .thzpkg package!\"\n".to_vec(),
                },
                PkgFile {
                    path: "/usr/share/doc/hello-dev/README.txt".into(),
                    mode: 0o644,
                    data: b"hello-dev 1.0.0 installed via thzpkg.\n".to_vec(),
                },
            ],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "forensic-kit".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Digital forensics & Blue-Team triage playbook".into(),
                maintainer: "THZ-BSD SecTeam".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![
                PkgFile {
                    path: "/usr/local/bin/forensic-triage".into(),
                    mode: 0o755,
                    data: b"#!/bin/sh\nforensics\necho \"--- PE32 System32 Hash ---\"\nsha256sum /home/root/.wine/drive_c/windows/system32/hello.exe\n".to_vec(),
                },
                PkgFile {
                    path: "/usr/share/doc/forensic-kit/PLAYBOOK.txt".into(),
                    mode: 0o644,
                    data: b"THZ-BSD Forensics Playbook:\n1. forensics (live VFS/proc/hash triage)\n2. sha256sum <file>\n3. hexdump <file> | head -n 20\n4. strings <file>\n5. wine --info <file.exe>\n".to_vec(),
                },
            ],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "sec-audit".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Blue/Red Team configuration & sysctl security auditor".into(),
                maintainer: "THZ-BSD SecTeam".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![PkgFile {
                path: "/usr/local/bin/sec-audit".into(),
                mode: 0o755,
                data: b"#!/bin/sh\necho \"=== THZ-BSD Security Audit ===\"\nsysctl net.inet.ip.forwarding kern.hostname hw.arch_tier\ncat /etc/passwd\nifconfig\n".to_vec(),
            }],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "dev-toolkit".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "Developer environment & package inspection helpers".into(),
                maintainer: "THZ-BSD Ports".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![PkgFile {
                path: "/usr/local/bin/devcheck".into(),
                mode: 0o755,
                data: b"#!/bin/sh\necho \"=== THZ-BSD Developer Check ===\"\nuname -a\nthzpkg list\nthz-wm status\nkbdmap status\n".to_vec(),
            }],
        },
        ThzPkg {
            manifest: PkgManifest {
                name: "thz-desktop".into(),
                version: "1.0.0".into(),
                arch: "noarch".into(),
                description: "THZ-BSD native Wayland desktop session & app suite".into(),
                maintainer: "THZ-BSD Desktop Team".into(),
                license: "BSD-2-Clause".into(),
                depends: vec![],
            },
            files: vec![
                PkgFile {
                    path: "/etc/xdg/thz-desktop/panel.conf".into(),
                    mode: 0o644,
                    data: b"top_panel=true\nbottom_taskbar=true\nshow_desktop_button=true\nworkspaces=4\n".to_vec(),
                },
                PkgFile {
                    path: "/usr/local/share/wayland-sessions/thz-desktop.desktop".into(),
                    mode: 0o644,
                    data: b"[Desktop Entry]\nName=THZ-Desktop (Wayland)\nComment=Pure-Rust THZ-BSD Wayland Desktop\nExec=startx\nType=Application\n".to_vec(),
                },
            ],
        },
    ];

    let mut count = 0usize;
    for pkg in packages {
        // Seed `.thzbuild` recipe + source bundle so local source builds take priority
        let src_path = format!(
            "{}/{}-{}.src",
            PKG_SRC_CACHE_DIR, pkg.manifest.name, pkg.manifest.version
        );
        let src_bundle = encode_source_bundle(&pkg.files);
        let _ = vfs.write_file(&src_path, &src_bundle, 0o644, now_ms);

        let port_dir = format!("{}/{}", PKG_PORTS_DIR, pkg.manifest.name);
        let _ = vfs.mkdir_p(&port_dir, 0o755, now_ms);
        let recipe = ThzBuildRecipe {
            prgnam: pkg.manifest.name.clone(),
            version: pkg.manifest.version.clone(),
            arch: pkg.manifest.arch.clone(),
            description: pkg.manifest.description.clone(),
            maintainer: pkg.manifest.maintainer.clone(),
            license: pkg.manifest.license.clone(),
            depends: pkg.manifest.depends.clone(),
            src_file: src_path,
            build_stage: "assemble".into(),
        };
        let recipe_path = format!("{}/{}.thzbuild", port_dir, pkg.manifest.name);
        let _ = vfs.write_file(&recipe_path, recipe.serialize().as_bytes(), 0o644, now_ms);

        // Also seed prebuilt `.thzpkg` archive as binary fallback
        let filename = format!("{}/{}-{}.thzpkg", PKG_CACHE_DIR, pkg.manifest.name, pkg.manifest.version);
        let encoded = pkg.encode();
        if vfs.write_file(&filename, &encoded, 0o644, now_ms).is_ok() {
            count += 1;
        }
    }

    // Seed 3 foreign-format sample packages (.deb, .rpm, Slackware .tar)
    let deb_bytes = crate::foreign::encode_sample_deb(
        "hello-deb",
        "1.0.0",
        "Debian .deb sample package",
        &[("/usr/local/bin/hello-deb", 0o755, b"#!/bin/sh\necho \"Hello from Debian .deb on THZ-BSD!\"\n")],
    );
    if vfs.write_file(&format!("{}/hello-deb_1.0.0_noarch.deb", PKG_CACHE_DIR), &deb_bytes, 0o644, now_ms).is_ok() {
        count += 1;
    }

    let rpm_bytes = crate::foreign::encode_sample_rpm(
        "hello-rpm",
        "1.0.0",
        "RPM .rpm sample package",
        &[("/usr/local/bin/hello-rpm", 0o755, b"#!/bin/sh\necho \"Hello from RPM .rpm on THZ-BSD!\"\n")],
    );
    if vfs.write_file(&format!("{}/hello-rpm-1.0.0.noarch.rpm", PKG_CACHE_DIR), &rpm_bytes, 0o644, now_ms).is_ok() {
        count += 1;
    }

    let slack_bytes = crate::foreign::encode_sample_slack_tar(
        "hello-slack",
        "Slackware .tar sample package",
        &[("/usr/local/bin/hello-slack", 0o755, b"#!/bin/sh\necho \"Hello from Slackware package on THZ-BSD!\"\n")],
    );
    if vfs.write_file(&format!("{}/hello-slack-1.0.0-noarch-1.tar", PKG_CACHE_DIR), &slack_bytes, 0o644, now_ms).is_ok() {
        count += 1;
    }

    count
}
