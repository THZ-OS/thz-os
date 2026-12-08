//! Source-first `.thzbuild` ports builder for THZ-BSD.
//!
//! Layout in VFS:
//! - `/usr/ports/<name>/<name>.thzbuild`  (build recipe)
//! - `/var/cache/thzpkg/src/<name>-<ver>.src` (source bundle)
//! - `/tmp/thzbuild.<name>/` (staging dir, cleaned after build)
//! - `/var/cache/thzpkg/<name>-<ver>-built.thzpkg` (locally built binary archive)

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_kernel::{NodeKind, Vfs};

use crate::format::{PkgError, PkgFile, PkgManifest, ThzPkg};
use crate::manager::PKG_CACHE_DIR;

pub const PKG_PORTS_DIR: &str = "/usr/ports";
pub const PKG_SRC_CACHE_DIR: &str = "/var/cache/thzpkg/src";

/// How an installed package was obtained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildOrigin {
    /// Built from source via a `.thzbuild` recipe on this machine.
    SourceBuild,
    /// Source/recipe unavailable; fell back to prebuilt binary archive.
    BinaryFallback,
    /// Installed directly from a prebuilt archive (`--bin` or file path).
    BinaryDirect,
}

impl BuildOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SourceBuild => "source (thzbuild)",
            Self::BinaryFallback => "binary (prebuilt fallback)",
            Self::BinaryDirect => "binary (direct)",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.starts_with("source") {
            Self::SourceBuild
        } else if s.contains("fallback") {
            Self::BinaryFallback
        } else {
            Self::BinaryDirect
        }
    }
}

/// Parsed `.thzbuild` port build recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThzBuildRecipe {
    pub prgnam: String,
    pub version: String,
    pub arch: String,
    pub description: String,
    pub maintainer: String,
    pub license: String,
    pub depends: Vec<String>,
    pub src_file: String,
    pub build_stage: String,
}

impl ThzBuildRecipe {
    pub fn serialize(&self) -> String {
        format!(
            "# THZ-BSD .thzbuild port recipe\n\
             PRGNAM={}\n\
             VERSION={}\n\
             ARCH={}\n\
             MAINTAINER={}\n\
             LICENSE={}\n\
             DESCRIPTION={}\n\
             DEPENDS={}\n\
             SRC_FILE={}\n\
             BUILD_STAGE={}\n",
            self.prgnam,
            self.version,
            self.arch,
            self.maintainer,
            self.license,
            self.description,
            self.depends.join(","),
            self.src_file,
            self.build_stage
        )
    }

    pub fn parse(txt: &str) -> Option<Self> {
        let mut prgnam = String::new();
        let mut version = String::from("1.0.0");
        let mut arch = String::from("noarch");
        let mut description = String::new();
        let mut maintainer = String::from("THZ-BSD Ports");
        let mut license = String::from("BSD-2-Clause");
        let mut depends = Vec::new();
        let mut src_file = String::new();
        let mut build_stage = String::from("assemble");

        for line in txt.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                match k.trim() {
                    "PRGNAM" => prgnam = v.trim().to_string(),
                    "VERSION" => version = v.trim().to_string(),
                    "ARCH" => arch = v.trim().to_string(),
                    "DESCRIPTION" => description = v.trim().to_string(),
                    "MAINTAINER" => maintainer = v.trim().to_string(),
                    "LICENSE" => license = v.trim().to_string(),
                    "DEPENDS" => {
                        depends = v
                            .split(',')
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty())
                            .map(|s| s.to_string())
                            .collect();
                    }
                    "SRC_FILE" => src_file = v.trim().to_string(),
                    "BUILD_STAGE" => build_stage = v.trim().to_string(),
                    _ => {}
                }
            }
        }

        if prgnam.is_empty() || src_file.is_empty() {
            return None;
        }

        Some(Self {
            prgnam,
            version,
            arch,
            description,
            maintainer,
            license,
            depends,
            src_file,
            build_stage,
        })
    }
}

/// Encode source files into a length-prefixed `.src` bundle (`THZSRC\x01`).
pub fn encode_source_bundle(files: &[PkgFile]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"THZSRC\x01\n");
    for f in files {
        let hdr = format!("@@FILE {} {:o} {}\n", f.path, f.mode, f.data.len());
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(&f.data);
        out.push(b'\n');
    }
    out
}

/// Decode a `.src` bundle into `PkgFile` entries.
pub fn decode_source_bundle(bytes: &[u8]) -> Option<Vec<PkgFile>> {
    if !bytes.starts_with(b"THZSRC\x01\n") {
        return None;
    }
    let mut pos = 8usize;
    let mut files = Vec::new();
    while pos < bytes.len() {
        let rest = &bytes[pos..];
        let nl = rest.iter().position(|&b| b == b'\n')?;
        let line = core::str::from_utf8(&rest[..nl]).ok()?.trim();
        pos += nl + 1;
        if line.is_empty() {
            continue;
        }
        let header = line.strip_prefix("@@FILE ")?;
        let mut parts = header.split_whitespace();
        let path = parts.next()?.to_string();
        let mode = u16::from_str_radix(parts.next()?, 8).ok()?;
        let len: usize = parts.next()?.parse().ok()?;
        if pos + len > bytes.len() {
            return None;
        }
        let data = bytes[pos..pos + len].to_vec();
        pos += len;
        if pos < bytes.len() && bytes[pos] == b'\n' {
            pos += 1;
        }
        files.push(PkgFile { path, mode, data });
    }
    Some(files)
}

/// Locate and parse `/usr/ports/<name>/<name>.thzbuild`.
pub fn load_recipe(vfs: &Vfs, name: &str) -> Result<ThzBuildRecipe, PkgError> {
    let recipe_path = format!("{}/{}/{}.thzbuild", PKG_PORTS_DIR, name, name);
    let bytes = vfs
        .read_file(&recipe_path)
        .map_err(|_| PkgError::NotFound(recipe_path))?;
    let txt = core::str::from_utf8(&bytes).map_err(|_| PkgError::CorruptedArchive)?;
    ThzBuildRecipe::parse(txt).ok_or(PkgError::CorruptedArchive)
}

/// List all port names available under `/usr/ports/`.
pub fn list_ports(vfs: &Vfs) -> Vec<ThzBuildRecipe> {
    let mut out = Vec::new();
    if let Ok(entries) = vfs.readdir(PKG_PORTS_DIR) {
        for e in entries {
            if e.kind == NodeKind::Directory {
                if let Ok(r) = load_recipe(vfs, &e.name) {
                    out.push(r);
                }
            }
        }
    }
    out
}

/// Build a `.thzpkg` archive from `/usr/ports/<name>/<name>.thzbuild` + its `SRC_FILE`.
/// Stages in `/tmp/thzbuild.<name>/`, produces `/var/cache/thzpkg/<name>-<ver>-built.thzpkg`,
/// and returns `(ThzPkg, output_archive_path)`.
pub fn build_from_port(
    vfs: &mut Vfs,
    name: &str,
    now_ms: u64,
) -> Result<(ThzPkg, String), PkgError> {
    let recipe = load_recipe(vfs, name)?;
    let src_bytes = vfs
        .read_file(&recipe.src_file)
        .map_err(|_| PkgError::NotFound(recipe.src_file.clone()))?;
    let src_files = decode_source_bundle(&src_bytes).ok_or(PkgError::CorruptedArchive)?;

    let stage_root = format!("/tmp/thzbuild.{}", recipe.prgnam);
    let stage_pkg = format!("{}/pkg", stage_root);
    let _ = vfs.remove_recursive(&stage_root, now_ms);
    let _ = vfs.mkdir_p(&stage_pkg, 0o755, now_ms);

    let mut built_files = Vec::with_capacity(src_files.len());
    for mut f in src_files {
        // Stamp locally-built shell scripts while preserving shebang
        if let Ok(txt) = core::str::from_utf8(&f.data) {
            if let Some(rest) = txt.strip_prefix("#!/bin/sh\n") {
                let stamped = format!(
                    "#!/bin/sh\n# Built on THZ-BSD from {}.thzbuild ({})\n{}",
                    recipe.prgnam, recipe.version, rest
                );
                f.data = stamped.into_bytes();
            }
        }
        let staged_path = format!("{}{}", stage_pkg, f.path);
        if let Some(pos) = staged_path.rfind('/') {
            let _ = vfs.mkdir_p(&staged_path[..pos], 0o755, now_ms);
        }
        vfs.write_file(&staged_path, &f.data, f.mode, now_ms)
            .map_err(|e| PkgError::VfsError(format!("{}", e)))?;
        built_files.push(f);
    }

    let pkg = ThzPkg {
        manifest: PkgManifest {
            name: recipe.prgnam.clone(),
            version: recipe.version.clone(),
            arch: recipe.arch.clone(),
            description: recipe.description.clone(),
            maintainer: recipe.maintainer.clone(),
            license: recipe.license.clone(),
            depends: recipe.depends.clone(),
        },
        files: built_files,
    };

    let _ = vfs.mkdir_p(PKG_CACHE_DIR, 0o755, now_ms);
    let out_path = format!(
        "{}/{}-{}-built.thzpkg",
        PKG_CACHE_DIR, recipe.prgnam, recipe.version
    );
    let encoded = pkg.encode();
    vfs.write_file(&out_path, &encoded, 0o644, now_ms)
        .map_err(|e| PkgError::VfsError(format!("{}", e)))?;

    let _ = vfs.remove_recursive(&stage_root, now_ms);
    Ok((pkg, out_path))
}
