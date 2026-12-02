//! Built-in local `.thzpkg` repository seeded into `/var/cache/thzpkg/`.

use alloc::format;
use alloc::string::ToString;
use alloc::vec;
use thz_kernel::Vfs;

use crate::format::{PkgFile, PkgManifest, ThzPkg};
use crate::manager::PKG_CACHE_DIR;

pub fn seed_builtin_repo(vfs: &mut Vfs, now_ms: u64) -> usize {
    let _ = vfs.mkdir_p(PKG_CACHE_DIR, 0o755, now_ms);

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
    ];

    let mut count = 0usize;
    for pkg in packages {
        let filename = format!("{}/{}-{}.thzpkg", PKG_CACHE_DIR, pkg.manifest.name, pkg.manifest.version);
        let encoded = pkg.encode();
        if vfs.write_file(&filename, &encoded, 0o644, now_ms).is_ok() {
            count += 1;
        }
    }
    count
}
