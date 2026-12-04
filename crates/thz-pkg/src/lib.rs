#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod codec;
pub mod foreign;
pub mod format;
pub mod manager;
pub mod repo;

pub use foreign::{decode_any, detect_format, is_pkg_filename, ForeignFormat};
pub use format::{PkgError, PkgFile, PkgManifest, ThzPkg, MAGIC};
pub use manager::{
    convert_to_thzpkg, info, install_bytes, install_from_repo, is_installed, list_available,
    list_installed, pack_from_vfs, remove, search, verify_installed, InstalledPkg, PKG_CACHE_DIR,
    PKG_DB_DIR,
};
pub use repo::seed_builtin_repo;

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
        assert_eq!(seeded, 13);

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
        let converted = convert_to_thzpkg(&deb_raw, "hello-deb.deb").unwrap();
        assert_eq!(&converted[0..8], MAGIC);
    }
}
