//! Package manager operations on `thz_kernel::Vfs`: install, dependency
//! resolution, reverse-dependency-checked removal, query, verify, and pack.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_kernel::{NodeKind, Vfs};

use crate::foreign::{decode_any, is_pkg_filename};
use crate::format::{PkgError, PkgFile, PkgManifest, ThzPkg};
use crate::ports::{self, BuildOrigin};

pub const PKG_DB_DIR: &str = "/var/db/thzpkg";
pub const PKG_CACHE_DIR: &str = "/var/cache/thzpkg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledPkg {
    pub manifest: PkgManifest,
    pub files: Vec<String>,
    pub origin: BuildOrigin,
}

pub fn install_bytes(vfs: &mut Vfs, bytes: &[u8], now_ms: u64) -> Result<InstalledPkg, PkgError> {
    let pkg = decode_any(bytes, "")?;
    let mut visiting = Vec::new();
    install_decoded(vfs, pkg, BuildOrigin::BinaryDirect, now_ms, &mut visiting)
}

pub fn convert_to_thzpkg(bytes: &[u8], filename_hint: &str) -> Result<Vec<u8>, PkgError> {
    let pkg = decode_any(bytes, filename_hint)?;
    Ok(pkg.encode())
}

/// Install a package by name or archive path.
/// Prioritizes building from `/usr/ports/<name>/<name>.thzbuild` + source bundle,
/// falling back to a prebuilt archive in `/var/cache/thzpkg/` when source is unavailable.
pub fn install_from_repo(
    vfs: &mut Vfs,
    name_or_path: &str,
    now_ms: u64,
) -> Result<Vec<InstalledPkg>, PkgError> {
    install_from_repo_with_mode(vfs, name_or_path, true, now_ms)
}

/// Install a package with explicit control over source-first priority (`prefer_source`).
pub fn install_from_repo_with_mode(
    vfs: &mut Vfs,
    name_or_path: &str,
    prefer_source: bool,
    now_ms: u64,
) -> Result<Vec<InstalledPkg>, PkgError> {
    let mut installed_now = Vec::new();
    let mut visiting = Vec::new();
    install_recursive(
        vfs,
        name_or_path,
        prefer_source,
        now_ms,
        &mut visiting,
        &mut installed_now,
    )?;
    Ok(installed_now)
}

fn install_recursive(
    vfs: &mut Vfs,
    name_or_path: &str,
    prefer_source: bool,
    now_ms: u64,
    visiting: &mut Vec<String>,
    installed_now: &mut Vec<InstalledPkg>,
) -> Result<(), PkgError> {
    let (pkg, origin) = if is_pkg_filename(name_or_path) && vfs.stat(name_or_path).is_ok() {
        let bytes = vfs
            .read_file(name_or_path)
            .map_err(|e| PkgError::VfsError(format!("{}", e)))?;
        (decode_any(&bytes, name_or_path)?, BuildOrigin::BinaryDirect)
    } else if prefer_source {
        if let Ok((built_pkg, _archive_path)) = ports::build_from_port(vfs, name_or_path, now_ms) {
            (built_pkg, BuildOrigin::SourceBuild)
        } else {
            let (bytes, hint) = find_repo_archive(vfs, name_or_path)?;
            (decode_any(&bytes, &hint)?, BuildOrigin::BinaryFallback)
        }
    } else {
        let (bytes, hint) = find_repo_archive(vfs, name_or_path)?;
        (decode_any(&bytes, &hint)?, BuildOrigin::BinaryDirect)
    };

    let pkg_name = pkg.manifest.name.clone();
    if is_installed(vfs, &pkg_name) {
        return Err(PkgError::AlreadyInstalled(pkg_name));
    }
    if visiting.contains(&pkg_name) {
        return Err(PkgError::DependencyCycle(pkg_name));
    }
    visiting.push(pkg_name);

    for dep in &pkg.manifest.depends {
        if !is_installed(vfs, dep) {
            install_recursive(vfs, dep, prefer_source, now_ms, visiting, installed_now)?;
        }
    }

    visiting.pop();
    let rec = write_pkg_to_vfs(vfs, pkg, origin, now_ms)?;
    installed_now.push(rec);
    Ok(())
}

fn install_decoded(
    vfs: &mut Vfs,
    pkg: ThzPkg,
    origin: BuildOrigin,
    now_ms: u64,
    visiting: &mut Vec<String>,
) -> Result<InstalledPkg, PkgError> {
    let name = pkg.manifest.name.clone();
    if is_installed(vfs, &name) {
        return Err(PkgError::AlreadyInstalled(name));
    }
    if visiting.contains(&name) {
        return Err(PkgError::DependencyCycle(name));
    }
    visiting.push(name);

    for dep in &pkg.manifest.depends {
        if !is_installed(vfs, dep) {
            let mut dummy = Vec::new();
            install_recursive(vfs, dep, true, now_ms, visiting, &mut dummy).map_err(|e| match e {
                PkgError::NotFound(_) => PkgError::DependencyMissing(dep.clone()),
                other => other,
            })?;
        }
    }

    visiting.pop();
    write_pkg_to_vfs(vfs, pkg, origin, now_ms)
}

fn write_pkg_to_vfs(
    vfs: &mut Vfs,
    pkg: ThzPkg,
    origin: BuildOrigin,
    now_ms: u64,
) -> Result<InstalledPkg, PkgError> {
    let mut owned_paths = Vec::with_capacity(pkg.files.len());
    for f in &pkg.files {
        let abs = Vfs::normalize_path("/", &f.path);
        if let Some(pos) = abs.rfind('/') {
            let parent = if pos == 0 { "/" } else { &abs[..pos] };
            let _ = vfs.mkdir_p(parent, 0o755, now_ms);
        }
        vfs.write_file(&abs, &f.data, f.mode, now_ms)
            .map_err(|e| PkgError::VfsError(format!("{}: {}", abs, e)))?;
        owned_paths.push(abs);
    }

    let _ = vfs.mkdir_p(PKG_DB_DIR, 0o755, now_ms);
    let rec = InstalledPkg {
        manifest: pkg.manifest,
        files: owned_paths,
        origin,
    };
    let meta = serialize_meta(&rec);
    let meta_path = format!("{}/{}.meta", PKG_DB_DIR, rec.manifest.name);
    vfs.write_file(&meta_path, meta.as_bytes(), 0o644, now_ms)
        .map_err(|e| PkgError::VfsError(format!("{}", e)))?;
    Ok(rec)
}

pub fn remove(vfs: &mut Vfs, name: &str, force: bool, now_ms: u64) -> Result<InstalledPkg, PkgError> {
    let target = info(vfs, name)?;
    if !force {
        let mut rev_deps = Vec::new();
        for inst in list_installed(vfs) {
            if inst.manifest.name != name && inst.manifest.depends.iter().any(|d| d == name) {
                rev_deps.push(inst.manifest.name);
            }
        }
        if !rev_deps.is_empty() {
            return Err(PkgError::RequiredBy(rev_deps));
        }
    }

    for path in &target.files {
        let _ = vfs.unlink(path, now_ms);
    }
    let meta_path = format!("{}/{}.meta", PKG_DB_DIR, name);
    let _ = vfs.unlink(&meta_path, now_ms);
    Ok(target)
}

pub fn is_installed(vfs: &Vfs, name: &str) -> bool {
    let meta_path = format!("{}/{}.meta", PKG_DB_DIR, name);
    vfs.stat(&meta_path).is_ok()
}

pub fn info(vfs: &Vfs, name: &str) -> Result<InstalledPkg, PkgError> {
    let meta_path = format!("{}/{}.meta", PKG_DB_DIR, name);
    let bytes = vfs
        .read_file(&meta_path)
        .map_err(|_| PkgError::NotFound(name.to_string()))?;
    let txt = core::str::from_utf8(&bytes).map_err(|_| PkgError::CorruptedArchive)?;
    parse_meta(txt).ok_or_else(|| PkgError::CorruptedArchive)
}

pub fn list_installed(vfs: &Vfs) -> Vec<InstalledPkg> {
    let mut out = Vec::new();
    if let Ok(entries) = vfs.readdir(PKG_DB_DIR) {
        for e in entries {
            if e.kind == NodeKind::File && e.name.ends_with(".meta") {
                let name = e.name.trim_end_matches(".meta");
                if let Ok(pkg) = info(vfs, name) {
                    out.push(pkg);
                }
            }
        }
    }
    out
}

pub fn list_available(vfs: &Vfs) -> Vec<(String, PkgManifest)> {
    let mut out = Vec::new();
    if let Ok(entries) = vfs.readdir(PKG_CACHE_DIR) {
        for e in entries {
            if e.kind == NodeKind::File && is_pkg_filename(&e.name) {
                let path = format!("{}/{}", PKG_CACHE_DIR, e.name);
                if let Ok(bytes) = vfs.read_file(&path) {
                    if let Ok(pkg) = decode_any(&bytes, &e.name) {
                        out.push((e.name, pkg.manifest));
                    }
                }
            }
        }
    }
    out
}

pub fn search(vfs: &Vfs, query: &str) -> Vec<(String, PkgManifest)> {
    let q = query.to_lowercase();
    list_available(vfs)
        .into_iter()
        .filter(|(_, m)| {
            m.name.to_lowercase().contains(&q) || m.description.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn verify_installed(vfs: &Vfs, name: &str) -> Result<usize, PkgError> {
    let pkg = info(vfs, name)?;
    for f in &pkg.files {
        vfs.stat(f)
            .map_err(|_| PkgError::VfsError(format!("missing file: {}", f)))?;
    }
    Ok(pkg.files.len())
}

pub fn pack_from_vfs(
    vfs: &Vfs,
    src_dir: &str,
    manifest: PkgManifest,
) -> Result<Vec<u8>, PkgError> {
    let norm = Vfs::normalize_path("/", src_dir);
    let mut files = Vec::new();
    collect_dir_files(vfs, &norm, &norm, &mut files)?;
    let pkg = ThzPkg { manifest, files };
    Ok(pkg.encode())
}

fn collect_dir_files(
    vfs: &Vfs,
    root: &str,
    dir: &str,
    out: &mut Vec<PkgFile>,
) -> Result<(), PkgError> {
    let entries = vfs
        .readdir(dir)
        .map_err(|e| PkgError::VfsError(format!("{}: {}", dir, e)))?;
    for e in entries {
        let full = if dir == "/" {
            format!("/{}", e.name)
        } else {
            format!("{}/{}", dir, e.name)
        };
        match e.kind {
            NodeKind::Directory => collect_dir_files(vfs, root, &full, out)?,
            NodeKind::File => {
                let data = vfs
                    .read_file(&full)
                    .map_err(|err| PkgError::VfsError(format!("{}", err)))?;
                let rel = full.strip_prefix(root).unwrap_or(&full);
                let install_path = if rel.starts_with('/') {
                    rel.to_string()
                } else {
                    format!("/{}", rel)
                };
                out.push(PkgFile {
                    path: install_path,
                    mode: e.mode,
                    data,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

fn find_repo_archive(vfs: &Vfs, name: &str) -> Result<(Vec<u8>, String), PkgError> {
    if let Ok(entries) = vfs.readdir(PKG_CACHE_DIR) {
        for e in entries {
            if e.kind == NodeKind::File && is_pkg_filename(&e.name) {
                let path = format!("{}/{}", PKG_CACHE_DIR, e.name);
                if let Ok(bytes) = vfs.read_file(&path) {
                    if let Ok(pkg) = decode_any(&bytes, &e.name) {
                        if pkg.manifest.name == name {
                            return Ok((bytes, e.name));
                        }
                    }
                }
            }
        }
    }
    Err(PkgError::NotFound(name.to_string()))
}

fn serialize_meta(pkg: &InstalledPkg) -> String {
    let mut s = String::new();
    s.push_str(&format!("name={}\n", pkg.manifest.name));
    s.push_str(&format!("version={}\n", pkg.manifest.version));
    s.push_str(&format!("arch={}\n", pkg.manifest.arch));
    s.push_str(&format!("description={}\n", pkg.manifest.description));
    s.push_str(&format!("maintainer={}\n", pkg.manifest.maintainer));
    s.push_str(&format!("license={}\n", pkg.manifest.license));
    s.push_str(&format!("depends={}\n", pkg.manifest.depends.join(",")));
    s.push_str(&format!("origin={}\n", pkg.origin.as_str()));
    for f in &pkg.files {
        s.push_str(&format!("file={}\n", f));
    }
    s
}

fn parse_meta(txt: &str) -> Option<InstalledPkg> {
    let mut name = String::new();
    let mut version = String::new();
    let mut arch = String::new();
    let mut description = String::new();
    let mut maintainer = String::new();
    let mut license = String::new();
    let mut depends = Vec::new();
    let mut files = Vec::new();
    let mut origin = BuildOrigin::BinaryDirect;

    for line in txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k {
                "name" => name = v.to_string(),
                "version" => version = v.to_string(),
                "arch" => arch = v.to_string(),
                "description" => description = v.to_string(),
                "maintainer" => maintainer = v.to_string(),
                "license" => license = v.to_string(),
                "depends" => {
                    depends = v
                        .split(',')
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .collect();
                }
                "origin" => origin = BuildOrigin::from_str(v),
                "file" => files.push(v.to_string()),
                _ => {}
            }
        }
    }
    if name.is_empty() {
        return None;
    }
    Some(InstalledPkg {
        manifest: PkgManifest {
            name,
            version,
            arch,
            description,
            maintainer,
            license,
            depends,
        },
        files,
        origin,
    })
}
