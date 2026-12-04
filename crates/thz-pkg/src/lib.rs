#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod codec;
pub mod foreign;
pub mod format;
pub mod manager;
pub mod ports;
pub mod repo;

pub use foreign::{decode_any, detect_format, is_pkg_filename, ForeignFormat};
pub use format::{PkgError, PkgFile, PkgManifest, ThzPkg, MAGIC};
pub use manager::{
    convert_to_thzpkg, info, install_bytes, install_from_repo, install_from_repo_with_mode,
    is_installed, list_available, list_installed, pack_from_vfs, remove, search, verify_installed,
    InstalledPkg, PKG_CACHE_DIR, PKG_DB_DIR,
};
pub use repo::seed_builtin_repo;
pub use ports::{
    build_from_port, list_ports, BuildOrigin, ThzBuildRecipe, PKG_PORTS_DIR, PKG_SRC_CACHE_DIR,
};

#[cfg(test)]
mod tests {
    use super::*;
    use thz_abi::BootInfo;
    use thz_kernel::Kernel;

    #[test]
    fn compress_and_archive_roundtrip_and_crc_check() {
        let pkg = ThzPkg {
            manifest: PkgManifest {
                name: "demo".into(),
                version: "1.2.3".into(),
                arch: "noarch".into(),
                description: "Demo package".into(),
                maintainer: "THZ".into(),
                license: "BSD-2-Clause".into(),
                depends: alloc::vec!["base".into()],
            },
            files: alloc::vec![PkgFile {
                path: "/usr/local/bin/demo".into(),
                mode: 0o755,
                data: b"echo repeated repeated repeated repeated!\n".to_vec(),
            }],
        };

        let mut encoded = pkg.encode();
        let decoded = ThzPkg::decode(&encoded).unwrap();
        assert_eq!(decoded, pkg);

        // Corrupt last byte -> must fail CRC32 or decompression
        let last = encoded.len() - 1;
        encoded[last] ^= 0xFF;
        assert!(ThzPkg::decode(&encoded).is_err());
    }

    #[test]
    fn repo_dependency_install_and_reverse_dep_removal() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        let seeded = seed_builtin_repo(&mut k.vfs, 2000);
        assert_eq!(seeded, 12);

        // Installing sysaudit must auto-install bsd-fetch
        let installed = install_from_repo(&mut k.vfs, "sysaudit", 3000).unwrap();
        assert_eq!(installed.len(), 2);
        assert!(is_installed(&k.vfs, "bsd-fetch"));
        assert!(is_installed(&k.vfs, "sysaudit"));
        assert!(k.vfs.stat("/usr/local/bin/bsdfetch").is_ok());
        assert!(k.vfs.stat("/usr/local/bin/sysaudit").is_ok());
        assert_eq!(verify_installed(&k.vfs, "sysaudit").unwrap(), 1);

        // Removing bsd-fetch without force must fail (required by sysaudit)
        assert!(matches!(
            remove(&mut k.vfs, "bsd-fetch", false, 4000),
            Err(PkgError::RequiredBy(_))
        ));

        // Force remove or remove sysaudit first
        remove(&mut k.vfs, "sysaudit", false, 4000).unwrap();
        remove(&mut k.vfs, "bsd-fetch", false, 4000).unwrap();
        assert!(!is_installed(&k.vfs, "bsd-fetch"));
        assert!(k.vfs.stat("/usr/local/bin/bsdfetch").is_err());
    }

    #[test]
    fn pack_from_vfs_roundtrip() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        k.vfs.mkdir_p("/tmp/pkgroot/usr/local/bin", 0o755, 2000).unwrap();
        k.vfs
            .write_file("/tmp/pkgroot/usr/local/bin/custom", b"echo custom\n", 0o755, 2000)
            .unwrap();

        let bytes = pack_from_vfs(
            &k.vfs,
            "/tmp/pkgroot",
            PkgManifest {
                name: "custom".into(),
                version: "0.1.0".into(),
                arch: "noarch".into(),
                description: "Custom packed pkg".into(),
                maintainer: "root".into(),
                license: "BSD-2-Clause".into(),
                depends: alloc::vec![],
            },
        )
        .unwrap();

        let inst = install_bytes(&mut k.vfs, &bytes, 3000).unwrap();
        assert_eq!(inst.manifest.name, "custom");
        assert_eq!(
            k.vfs.read_file("/usr/local/bin/custom").unwrap(),
            b"echo custom\n"
        );
    }

    #[test]
    fn foreign_deb_rpm_slackware_install_and_convert() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        seed_builtin_repo(&mut k.vfs, 2000);

        for name in ["hello-deb", "hello-rpm", "hello-slack"] {
            let inst = install_from_repo(&mut k.vfs, name, 3000).unwrap();
            assert_eq!(inst.len(), 1);
            assert!(is_installed(&k.vfs, name));
        }
        assert!(k.vfs.stat("/usr/local/bin/hello-deb").is_ok());
        assert!(k.vfs.stat("/usr/local/bin/hello-rpm").is_ok());
        assert!(k.vfs.stat("/usr/local/bin/hello-slack").is_ok());

        let deb_raw = k.vfs.read_file("/var/cache/thzpkg/hello-deb_1.0.0_noarch.deb").unwrap();
        let converted = convert_to_thzpkg(&deb_raw, "hello-deb_1.0.0_noarch.deb").unwrap();
        assert!(converted.starts_with(MAGIC));
    }

    #[test]
    fn thzbuild_source_first_and_binary_fallback() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        seed_builtin_repo(&mut k.vfs, 2000);

        // 1. Source-first priority: bsd-fetch has .thzbuild + .src -> builds from source
        let built_inst = install_from_repo(&mut k.vfs, "bsd-fetch", 3000).unwrap();
        assert_eq!(built_inst.len(), 1);
        assert_eq!(built_inst[0].origin, BuildOrigin::SourceBuild);
        assert!(k
            .vfs
            .stat("/var/cache/thzpkg/bsd-fetch-1.0.0-built.thzpkg")
            .is_ok());

        // 2. Fallback when .src is missing: remove hello-dev src -> falls back to prebuilt .thzpkg
        k.vfs
            .unlink("/var/cache/thzpkg/src/hello-dev-1.0.0.src", 3500)
            .unwrap();
        let fb_inst = install_from_repo(&mut k.vfs, "hello-dev", 4000).unwrap();
        assert_eq!(fb_inst.len(), 1);
        assert_eq!(fb_inst[0].origin, BuildOrigin::BinaryFallback);

        // 3. Fallback when no .thzbuild exists (foreign .deb): uses prebuilt binary
        let deb_inst = install_from_repo(&mut k.vfs, "hello-deb", 5000).unwrap();
        assert_eq!(deb_inst[0].origin, BuildOrigin::BinaryFallback);
    }
}
