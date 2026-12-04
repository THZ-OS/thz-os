//! Chain-of-custody Merkle-tree generator and Markdown integrity verifier.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_kernel::{Kernel, NodeKind, Vfs};

use crate::sha256::sha256_hex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustodyEntry {
    pub path: String,
    pub size: usize,
    pub mtime_ms: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustodyVerifyResult {
    pub expected_merkle: String,
    pub actual_merkle: String,
    pub intact: usize,
    pub modified: Vec<String>,
    pub missing: Vec<String>,
}

/// Compute a deterministic binary SHA-256 Merkle root over hex hashes.
pub fn compute_merkle_root(hashes: &[String]) -> String {
    if hashes.is_empty() {
        return sha256_hex(b"");
    }
    let mut layer: Vec<String> = hashes.to_vec();
    while layer.len() > 1 {
        if layer.len() % 2 == 1 {
            let last = layer.last().cloned().unwrap();
            layer.push(last);
        }
        let mut next = Vec::with_capacity(layer.len() / 2);
        for pair in layer.chunks_exact(2) {
            let combined = format!("{}{}", pair[0], pair[1]);
            next.push(sha256_hex(combined.as_bytes()));
        }
        layer = next;
    }
    layer.into_iter().next().unwrap_or_else(|| sha256_hex(b""))
}

fn collect_entries(vfs: &Vfs, path: &str, out: &mut Vec<CustodyEntry>) -> Result<(), String> {
    let norm = Vfs::normalize_path("/", path);
    let st = vfs.stat(&norm).map_err(|e| format!("{}: {}", norm, e))?;
    match st.kind {
        NodeKind::File => {
            let data = vfs.read_file(&norm).map_err(|e| format!("{}: {}", norm, e))?;
            out.push(CustodyEntry {
                path: norm,
                size: data.len(),
                mtime_ms: st.mtime_ms,
                sha256: sha256_hex(&data),
            });
        }
        NodeKind::Directory => {
            let children = vfs.readdir(&norm).map_err(|e| format!("{}: {}", norm, e))?;
            for c in children {
                let child_path = if norm == "/" {
                    format!("/{}", c.name)
                } else {
                    format!("{}/{}", norm, c.name)
                };
                if c.kind == NodeKind::File || c.kind == NodeKind::Directory {
                    collect_entries(vfs, &child_path, out)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Generate a Chain-of-Custody Markdown report with SHA-256 hashes & Merkle root.
pub fn generate_custody_markdown(
    kernel: &Kernel,
    target_paths: &[String],
    case_id: &str,
) -> Result<(String, String, usize), String> {
    let mut entries = Vec::new();
    for p in target_paths {
        collect_entries(&kernel.vfs, p, &mut entries)?;
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));

    let hashes: Vec<String> = entries.iter().map(|e| e.sha256.clone()).collect();
    let merkle = compute_merkle_root(&hashes);

    let mut md = format!(
        "# THZ-BSD Digital Forensics Chain of Custody\n\n\
         - **Case-ID:** `{}`\n\
         - **Timestamp-Epoch-S:** `{}`\n\
         - **Host-Arch:** `{}` ({})\n\
         - **Artifact-Count:** `{}`\n\
         - **Merkle-Root:** `{}`\n\n\
         | Path | Bytes | SHA-256 |\n\
         | --- | ---: | --- |\n",
        case_id,
        kernel.epoch_secs(),
        kernel.boot_info.arch,
        kernel.boot_info.platform,
        entries.len(),
        merkle
    );
    for e in &entries {
        md.push_str(&format!("| `{}` | {} | `{}` |\n", e.path, e.size, e.sha256));
    }
    Ok((md, merkle, entries.len()))
}

/// Verify an existing Chain-of-Custody Markdown report against live VFS state.
pub fn verify_custody_markdown(vfs: &Vfs, markdown: &str) -> CustodyVerifyResult {
    let mut expected_merkle = String::new();
    let mut intact = 0usize;
    let mut modified = Vec::new();
    let mut missing = Vec::new();
    let mut actual_hashes = Vec::new();

    for line in markdown.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("- **Merkle-Root:**") {
            expected_merkle = rest.trim().trim_matches('`').to_string();
            continue;
        }
        if t.starts_with("| `/") {
            let cols: Vec<&str> = t.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            if cols.len() >= 3 {
                let path = cols[0].trim_matches('`').to_string();
                let exp_hash = cols[2].trim_matches('`').to_string();
                match vfs.read_file(&path) {
                    Ok(data) => {
                        let got = sha256_hex(&data);
                        actual_hashes.push(got.clone());
                        if got == exp_hash {
                            intact += 1;
                        } else {
                            modified.push(path);
                        }
                    }
                    Err(_) => {
                        missing.push(path);
                    }
                }
            }
        }
    }

    let actual_merkle = compute_merkle_root(&actual_hashes);
    CustodyVerifyResult {
        expected_merkle,
        actual_merkle,
        intact,
        modified,
        missing,
    }
}
