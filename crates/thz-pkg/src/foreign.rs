//! Pure-Rust `no_std` parsers and converters for foreign Linux/UNIX package formats:
//! - Debian `.deb` (`ar` archive + `control.tar` + `data.tar`)
//! - RedHat/Fedora `.rpm` (96-byte Lead + RPM Header + SVR4 `cpio` `070701`)
//! - Slackware `.tar` / `.tar.xz` / `.txz` (USTAR TAR + `install/slack-desc`)

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::format::{PkgError, PkgFile, PkgManifest, ThzPkg, MAGIC};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForeignFormat {
    ThzPkg,
    Deb,
    Rpm,
    SlackTar,
    SlackTarXz,
    SlackTarGz,
}

pub fn is_pkg_filename(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".thzpkg")
        || lower.ends_with(".deb")
        || lower.ends_with(".rpm")
        || lower.ends_with(".tar")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".txz")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
}

pub fn detect_format(bytes: &[u8], hint: &str) -> ForeignFormat {
    if bytes.len() >= 8 && &bytes[0..8] == MAGIC {
        return ForeignFormat::ThzPkg;
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"!<arch>\n" {
        return ForeignFormat::Deb;
    }
    if bytes.len() >= 4 && bytes[0..4] == [0xED, 0xAB, 0xEE, 0xDB] {
        return ForeignFormat::Rpm;
    }
    if bytes.len() >= 6 && bytes[0..6] == [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00] {
        return ForeignFormat::SlackTarXz;
    }
    if bytes.len() >= 2 && bytes[0..2] == [0x1F, 0x8B] {
        return ForeignFormat::SlackTarGz;
    }
    let lower = hint.to_lowercase();
    if lower.ends_with(".deb") {
        ForeignFormat::Deb
    } else if lower.ends_with(".rpm") {
        ForeignFormat::Rpm
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        ForeignFormat::SlackTarXz
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        ForeignFormat::SlackTarGz
    } else {
        ForeignFormat::SlackTar
    }
}

pub fn decode_any(bytes: &[u8], hint: &str) -> Result<ThzPkg, PkgError> {
    match detect_format(bytes, hint) {
        ForeignFormat::ThzPkg => ThzPkg::decode(bytes),
        ForeignFormat::Deb => parse_deb(bytes),
        ForeignFormat::Rpm => parse_rpm(bytes),
        ForeignFormat::SlackTar => parse_slackware_tar(bytes, hint),
        ForeignFormat::SlackTarXz => Err(PkgError::VfsError(
            "compressed .tar.xz stream detected; run `thz-pkgbuild convert <in.tar.xz> <out.thzpkg>` on host or provide uncompressed .tar".into(),
        )),
        ForeignFormat::SlackTarGz => Err(PkgError::VfsError(
            "compressed .tar.gz stream detected; run `thz-pkgbuild convert <in.tar.gz> <out.thzpkg>` on host or provide uncompressed .tar".into(),
        )),
    }
}

/// Parses a 512-byte USTAR TAR archive into `(path, mode, data)` entries.
pub fn parse_ustar_tar(tar: &[u8]) -> Result<Vec<(String, u16, Vec<u8>)>, PkgError> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 512 <= tar.len() {
        let hdr = &tar[pos..pos + 512];
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        let name_raw = read_cstr(&hdr[0..100]);
        let mode = parse_octal(&hdr[100..108]).unwrap_or(0o644) as u16;
        let size = parse_octal(&hdr[124..136]).unwrap_or(0);
        let typeflag = hdr[156];
        let prefix = read_cstr(&hdr[345..500]);
        pos += 512;

        if pos + size > tar.len() {
            return Err(PkgError::CorruptedArchive);
        }
        let full_path = if prefix.is_empty() {
            name_raw
        } else {
            format!("{}/{}", prefix, name_raw)
        };
        let clean_path = full_path.trim_start_matches("./").trim_start_matches('/');
        if (typeflag == b'0' || typeflag == 0) && !clean_path.is_empty() {
            out.push((format!("/{}", clean_path), mode, tar[pos..pos + size].to_vec()));
        }
        let padded = (size + 511) & !511;
        pos += padded;
    }
    Ok(out)
}

/// Parses a Debian `.deb` (`!<arch>\n` + `control.tar` + `data.tar`).
pub fn parse_deb(bytes: &[u8]) -> Result<ThzPkg, PkgError> {
    if bytes.len() < 8 || &bytes[0..8] != b"!<arch>\n" {
        return Err(PkgError::InvalidMagic);
    }
    let mut pos = 8usize;
    let mut control_tar: Option<&[u8]> = None;
    let mut data_tar: Option<&[u8]> = None;

    while pos + 60 <= bytes.len() {
        let hdr = &bytes[pos..pos + 60];
        let name = core::str::from_utf8(&hdr[0..16])
            .unwrap_or("")
            .trim()
            .trim_end_matches('/');
        let size_str = core::str::from_utf8(&hdr[48..58]).unwrap_or("0").trim();
        let size: usize = size_str.parse().map_err(|_| PkgError::CorruptedArchive)?;
        pos += 60;
        if pos + size > bytes.len() {
            return Err(PkgError::CorruptedArchive);
        }
        let member = &bytes[pos..pos + size];
        if name == "control.tar" {
            control_tar = Some(member);
        } else if name == "data.tar" {
            data_tar = Some(member);
        } else if name.starts_with("control.tar.") || name.starts_with("data.tar.") {
            return Err(PkgError::VfsError(format!(
                "compressed .deb member '{}' requires host `thz-pkgbuild convert`",
                name
            )));
        }
        pos += size + (size % 2);
    }

    let mut manifest = PkgManifest {
        name: "deb-pkg".into(),
        version: "1.0.0".into(),
        arch: "noarch".into(),
        description: "Debian .deb package".into(),
        maintainer: "Debian".into(),
        license: "Unknown".into(),
        depends: Vec::new(),
    };

    if let Some(ctar) = control_tar {
        for (p, _, data) in parse_ustar_tar(ctar)? {
            if p.ends_with("/control") || p == "/control" {
                let txt = core::str::from_utf8(&data).unwrap_or("");
                for line in txt.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        let val = v.trim();
                        match k.trim() {
                            "Package" => manifest.name = val.to_string(),
                            "Version" => manifest.version = val.to_string(),
                            "Architecture" => manifest.arch = val.to_string(),
                            "Description" => manifest.description = val.to_string(),
                            "Maintainer" => manifest.maintainer = val.to_string(),
                            "Depends" => {
                                manifest.depends = val
                                    .split(',')
                                    .map(|d| d.split_whitespace().next().unwrap_or("").trim())
                                    .filter(|d| !d.is_empty())
                                    .map(|d| d.to_string())
                                    .collect();
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    let mut files = Vec::new();
    if let Some(dtar) = data_tar {
        for (path, mode, data) in parse_ustar_tar(dtar)? {
            files.push(PkgFile { path, mode, data });
        }
    }

    Ok(ThzPkg { manifest, files })
}

/// Parses an RPM v3/v4 `.rpm` (Lead + Signature Header + Main Header + SVR4 `cpio` `070701`).
pub fn parse_rpm(bytes: &[u8]) -> Result<ThzPkg, PkgError> {
    if bytes.len() < 96 || bytes[0..4] != [0xED, 0xAB, 0xEE, 0xDB] {
        return Err(PkgError::InvalidMagic);
    }
    let mut pos = 96usize;
    // Signature header (padded to 8-byte boundary)
    let (_sig_tags, sig_end) = parse_rpm_header(&bytes[pos..])?;
    pos += (sig_end + 7) & !7;
    if pos >= bytes.len() {
        return Err(PkgError::CorruptedArchive);
    }

    // Main header
    let (tags, hdr_end) = parse_rpm_header(&bytes[pos..])?;
    pos += hdr_end;

    let mut manifest = PkgManifest {
        name: "rpm-pkg".into(),
        version: "1.0.0".into(),
        arch: "noarch".into(),
        description: "RPM package".into(),
        maintainer: "RPM".into(),
        license: "Unknown".into(),
        depends: Vec::new(),
    };
    for (tag, val) in tags {
        match tag {
            1000 => manifest.name = val,
            1001 => manifest.version = val,
            1004 => manifest.description = val,
            1022 => manifest.arch = val,
            _ => {}
        }
    }

    let payload = &bytes[pos..];
    if payload.len() >= 6 && &payload[0..6] == b"070701" {
        let files = parse_cpio_newc(payload)?;
        Ok(ThzPkg { manifest, files })
    } else {
        Err(PkgError::VfsError(
            "compressed RPM payload requires host `thz-pkgbuild convert`".into(),
        ))
    }
}

/// Parses a Slackware `.tar` archive (USTAR + optional `install/slack-desc`).
pub fn parse_slackware_tar(bytes: &[u8], hint: &str) -> Result<ThzPkg, PkgError> {
    let entries = parse_ustar_tar(bytes)?;
    let fallback_name = hint
        .rsplit('/')
        .next()
        .unwrap_or("slack-pkg")
        .split('-')
        .next()
        .unwrap_or("slack-pkg")
        .to_string();

    let mut manifest = PkgManifest {
        name: fallback_name,
        version: "1.0.0".into(),
        arch: "noarch".into(),
        description: "Slackware package".into(),
        maintainer: "Slackware".into(),
        license: "BSD-2-Clause".into(),
        depends: Vec::new(),
    };

    let mut files = Vec::new();
    for (path, mode, data) in entries {
        if path == "/install/slack-desc" {
            let txt = core::str::from_utf8(&data).unwrap_or("");
            for line in txt.lines() {
                if let Some((pkg_n, desc)) = line.split_once(':') {
                    let pkg_n = pkg_n.trim();
                    if !pkg_n.is_empty() && !pkg_n.starts_with('#') {
                        manifest.name = pkg_n.to_string();
                        if !desc.trim().is_empty() {
                            manifest.description = desc.trim().to_string();
                            break;
                        }
                    }
                }
            }
            continue;
        }
        if path.starts_with("/install/") {
            continue;
        }
        files.push(PkgFile { path, mode, data });
    }

    Ok(ThzPkg { manifest, files })
}

// --- Sample Foreign Package Builders (used for built-in repo & unit tests) ---

pub fn encode_sample_deb(name: &str, version: &str, desc: &str, files: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let control_txt = format!(
        "Package: {}\nVersion: {}\nArchitecture: noarch\nMaintainer: THZ-BSD\nDescription: {}\n",
        name, version, desc
    );
    let ctar = build_ustar_tar(&[("./control", 0o644, control_txt.as_bytes())]);
    let dtar = build_ustar_tar(files);

    let mut out = b"!<arch>\n".to_vec();
    append_ar_member(&mut out, "debian-binary", b"2.0\n");
    append_ar_member(&mut out, "control.tar", &ctar);
    append_ar_member(&mut out, "data.tar", &dtar);
    out
}

pub fn encode_sample_rpm(name: &str, version: &str, desc: &str, files: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let mut out = vec![0u8; 96];
    out[0..4].copy_from_slice(&[0xED, 0xAB, 0xEE, 0xDB]);
    out[4] = 3; // Major v3
    out[79] = 1; // Signature type 5 / header

    // Minimal empty signature header (16 bytes)
    let sig = build_rpm_header(&[]);
    out.extend_from_slice(&sig);
    while out.len() % 8 != 0 {
        out.push(0);
    }

    let hdr = build_rpm_header(&[
        (1000, name),
        (1001, version),
        (1004, desc),
        (1022, "noarch"),
    ]);
    out.extend_from_slice(&hdr);
    out.extend_from_slice(&build_cpio_newc(files));
    out
}

pub fn encode_sample_slack_tar(name: &str, desc: &str, files: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let slack_desc = format!("{}: {}\n", name, desc);
    let mut entries: Vec<(&str, u16, &[u8])> = vec![("./install/slack-desc", 0o644, slack_desc.as_bytes())];
    entries.extend_from_slice(files);
    build_ustar_tar(&entries)
}

// --- Low-level format helpers ---

fn read_cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..end]).unwrap_or("").trim().to_string()
}

fn parse_octal(b: &[u8]) -> Option<usize> {
    let s = core::str::from_utf8(b).ok()?.trim_matches(|c: char| c == '\0' || c == ' ');
    if s.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(s, 8).ok()
}

fn build_ustar_tar(entries: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(path, mode, data) in entries {
        let mut hdr = [0u8; 512];
        let clean = path.trim_start_matches('/');
        let nb = clean.as_bytes();
        let nlen = nb.len().min(100);
        hdr[0..nlen].copy_from_slice(&nb[..nlen]);
        hdr[100..108].copy_from_slice(format!("{:07o}\0", mode).as_bytes());
        hdr[108..116].copy_from_slice(b"0000000\0");
        hdr[116..124].copy_from_slice(b"0000000\0");
        hdr[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
        hdr[136..148].copy_from_slice(b"00000000000\0");
        hdr[148..156].copy_from_slice(b"        ");
        hdr[156] = b'0';
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        let cksum: u32 = hdr.iter().map(|&b| b as u32).sum();
        hdr[148..156].copy_from_slice(format!("{:06o}\0 ", cksum).as_bytes());

        out.extend_from_slice(&hdr);
        out.extend_from_slice(data);
        let rem = data.len() % 512;
        if rem != 0 {
            out.resize(out.len() + (512 - rem), 0);
        }
    }
    out.resize(out.len() + 1024, 0);
    out
}

fn append_ar_member(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let hdr = format!("{:<16}0           0     0     100644  {:<10}`\n", name, data.len());
    out.extend_from_slice(&hdr.as_bytes()[..60]);
    out.extend_from_slice(data);
    if data.len() % 2 != 0 {
        out.push(b'\n');
    }
}

fn parse_rpm_header(buf: &[u8]) -> Result<(Vec<(u32, String)>, usize), PkgError> {
    if buf.len() < 16 || buf[0..4] != [0x8E, 0xAD, 0xE8, 0x01] {
        return Err(PkgError::CorruptedArchive);
    }
    let nindex = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    let hsize = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]) as usize;
    let idx_start = 16usize;
    let store_start = idx_start + nindex * 16;
    let total = store_start + hsize;
    if total > buf.len() {
        return Err(PkgError::CorruptedArchive);
    }
    let store = &buf[store_start..total];
    let mut tags = Vec::new();
    for i in 0..nindex {
        let e = &buf[idx_start + i * 16..idx_start + (i + 1) * 16];
        let tag = u32::from_be_bytes([e[0], e[1], e[2], e[3]]);
        let typ = u32::from_be_bytes([e[4], e[5], e[6], e[7]]);
        let off = u32::from_be_bytes([e[8], e[9], e[10], e[11]]) as usize;
        if (typ == 6 || typ == 8 || typ == 9) && off < store.len() {
            tags.push((tag, read_cstr(&store[off..])));
        }
    }
    Ok((tags, total))
}

fn build_rpm_header(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut store = Vec::new();
    let mut idx = Vec::new();
    for &(tag, val) in entries {
        let off = store.len() as u32;
        store.extend_from_slice(val.as_bytes());
        store.push(0);
        idx.extend_from_slice(&tag.to_be_bytes());
        idx.extend_from_slice(&6u32.to_be_bytes()); // STRING
        idx.extend_from_slice(&off.to_be_bytes());
        idx.extend_from_slice(&1u32.to_be_bytes());
    }
    let mut out = vec![0x8E, 0xAD, 0xE8, 0x01, 0, 0, 0, 0];
    out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    out.extend_from_slice(&(store.len() as u32).to_be_bytes());
    out.extend_from_slice(&idx);
    out.extend_from_slice(&store);
    out
}

fn parse_cpio_newc(buf: &[u8]) -> Result<Vec<PkgFile>, PkgError> {
    let mut files = Vec::new();
    let mut pos = 0usize;
    while pos + 110 <= buf.len() {
        if &buf[pos..pos + 6] != b"070701" {
            return Err(PkgError::CorruptedArchive);
        }
        let mode = u32::from_str_radix(core::str::from_utf8(&buf[pos + 14..pos + 22]).unwrap_or("0"), 16).unwrap_or(0o644) as u16;
        let filesize = usize::from_str_radix(core::str::from_utf8(&buf[pos + 54..pos + 62]).unwrap_or("0"), 16).unwrap_or(0);
        let namesize = usize::from_str_radix(core::str::from_utf8(&buf[pos + 94..pos + 102]).unwrap_or("0"), 16).unwrap_or(0);
        pos += 110;
        if pos + namesize > buf.len() {
            return Err(PkgError::CorruptedArchive);
        }
        let name = read_cstr(&buf[pos..pos + namesize]);
        pos = (pos + namesize + 3) & !3;
        if name == "TRAILER!!!" {
            break;
        }
        if pos + filesize > buf.len() {
            return Err(PkgError::CorruptedArchive);
        }
        let data = buf[pos..pos + filesize].to_vec();
        pos = (pos + filesize + 3) & !3;
        let clean = name.trim_start_matches("./").trim_start_matches('/');
        if !clean.is_empty() && (mode & 0o170000) != 0o040000 {
            files.push(PkgFile {
                path: format!("/{}", clean),
                mode: mode & 0o777,
                data,
            });
        }
    }
    Ok(files)
}

fn build_cpio_newc(files: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (idx, &(path, mode, data)) in files.iter().enumerate() {
        let clean = path.trim_start_matches('/');
        let namesize = clean.len() + 1;
        let hdr = format!(
            "070701{:08x}{:08x}00000000000000000000000100000000{:08x}00000000000000000000000000000000{:08x}00000000",
            idx + 1,
            0o100000 | (mode as u32),
            data.len(),
            namesize
        );
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(clean.as_bytes());
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    let trailer = "07070100000000000000000000000000000000000000010000000000000000000000000000000000000000000000000000000b00000000TRAILER!!!\0";
    out.extend_from_slice(trailer.as_bytes());
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}
