//! `.thzpkg` binary archive format:
//! Header: `"THZPKG\x01\x00"` (8B) | uncompressed_len (u32 LE) | crc32 (u32 LE) | LZSS payload

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

use crate::codec;

pub const MAGIC: &[u8; 8] = b"THZPKG\x01\x00";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PkgError {
    InvalidMagic,
    CorruptedArchive,
    ChecksumMismatch { expected: u32, actual: u32 },
    NotFound(String),
    AlreadyInstalled(String),
    DependencyMissing(String),
    DependencyCycle(String),
    RequiredBy(Vec<String>),
    VfsError(String),
}

impl fmt::Display for PkgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PkgError::InvalidMagic => write!(f, "invalid .thzpkg magic header"),
            PkgError::CorruptedArchive => write!(f, "corrupted .thzpkg payload"),
            PkgError::ChecksumMismatch { expected, actual } => {
                write!(f, "CRC32 mismatch (expected {:#010x}, got {:#010x})", expected, actual)
            }
            PkgError::NotFound(s) => write!(f, "package not found: {}", s),
            PkgError::AlreadyInstalled(s) => write!(f, "package already installed: {}", s),
            PkgError::DependencyMissing(s) => write!(f, "missing dependency: {}", s),
            PkgError::DependencyCycle(s) => write!(f, "dependency cycle detected at: {}", s),
            PkgError::RequiredBy(deps) => {
                write!(f, "required by installed package(s): {}", deps.join(", "))
            }
            PkgError::VfsError(s) => write!(f, "VFS error: {}", s),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PkgManifest {
    pub name: String,
    pub version: String,
    pub arch: String,
    pub description: String,
    pub maintainer: String,
    pub license: String,
    pub depends: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PkgFile {
    pub path: String,
    pub mode: u16,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThzPkg {
    pub manifest: PkgManifest,
    pub files: Vec<PkgFile>,
}

impl ThzPkg {
    pub fn encode(&self) -> Vec<u8> {
        let mut raw = Vec::new();
        write_str(&mut raw, &self.manifest.name);
        write_str(&mut raw, &self.manifest.version);
        write_str(&mut raw, &self.manifest.arch);
        write_str(&mut raw, &self.manifest.description);
        write_str(&mut raw, &self.manifest.maintainer);
        write_str(&mut raw, &self.manifest.license);
        raw.extend_from_slice(&(self.manifest.depends.len() as u16).to_le_bytes());
        for d in &self.manifest.depends {
            write_str(&mut raw, d);
        }

        raw.extend_from_slice(&(self.files.len() as u32).to_le_bytes());
        for f in &self.files {
            write_str(&mut raw, &f.path);
            raw.extend_from_slice(&f.mode.to_le_bytes());
            raw.extend_from_slice(&(f.data.len() as u32).to_le_bytes());
            raw.extend_from_slice(&f.data);
        }

        let checksum = codec::crc32(&raw);
        let compressed = codec::compress(&raw);

        let mut out = Vec::with_capacity(16 + compressed.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&compressed);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PkgError> {
        if bytes.len() < 16 || &bytes[0..8] != MAGIC {
            return Err(PkgError::InvalidMagic);
        }
        let expected_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let expected_crc = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let raw = codec::decompress(&bytes[16..], expected_len).ok_or(PkgError::CorruptedArchive)?;
        let actual_crc = codec::crc32(&raw);
        if actual_crc != expected_crc {
            return Err(PkgError::ChecksumMismatch {
                expected: expected_crc,
                actual: actual_crc,
            });
        }

        let mut pos = 0usize;
        let name = read_str(&raw, &mut pos)?;
        let version = read_str(&raw, &mut pos)?;
        let arch = read_str(&raw, &mut pos)?;
        let description = read_str(&raw, &mut pos)?;
        let maintainer = read_str(&raw, &mut pos)?;
        let license = read_str(&raw, &mut pos)?;

        let dep_cnt = read_u16(&raw, &mut pos)? as usize;
        let mut depends = Vec::with_capacity(dep_cnt);
        for _ in 0..dep_cnt {
            depends.push(read_str(&raw, &mut pos)?);
        }

        let file_cnt = read_u32(&raw, &mut pos)? as usize;
        let mut files = Vec::with_capacity(file_cnt);
        for _ in 0..file_cnt {
            let path = read_str(&raw, &mut pos)?;
            let mode = read_u16(&raw, &mut pos)?;
            let dlen = read_u32(&raw, &mut pos)? as usize;
            if pos + dlen > raw.len() {
                return Err(PkgError::CorruptedArchive);
            }
            let data = raw[pos..pos + dlen].to_vec();
            pos += dlen;
            files.push(PkgFile { path, mode, data });
        }

        Ok(Self {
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
        })
    }

    pub fn summary_line(&self) -> String {
        format!("{}-{} ({})", self.manifest.name, self.manifest.version, self.manifest.arch)
    }
}

fn write_str(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    buf.extend_from_slice(&(b.len() as u16).to_le_bytes());
    buf.extend_from_slice(b);
}

fn read_u16(buf: &[u8], pos: &mut usize) -> Result<u16, PkgError> {
    if *pos + 2 > buf.len() {
        return Err(PkgError::CorruptedArchive);
    }
    let v = u16::from_le_bytes([buf[*pos], buf[*pos + 1]]);
    *pos += 2;
    Ok(v)
}

fn read_u32(buf: &[u8], pos: &mut usize) -> Result<u32, PkgError> {
    if *pos + 4 > buf.len() {
        return Err(PkgError::CorruptedArchive);
    }
    let v = u32::from_le_bytes([buf[*pos], buf[*pos + 1], buf[*pos + 2], buf[*pos + 3]]);
    *pos += 4;
    Ok(v)
}

fn read_str(buf: &[u8], pos: &mut usize) -> Result<String, PkgError> {
    let len = read_u16(buf, pos)? as usize;
    if *pos + len > buf.len() {
        return Err(PkgError::CorruptedArchive);
    }
    let s = core::str::from_utf8(&buf[*pos..*pos + len])
        .map_err(|_| PkgError::CorruptedArchive)?
        .to_string();
    *pos += len;
    Ok(s)
}
