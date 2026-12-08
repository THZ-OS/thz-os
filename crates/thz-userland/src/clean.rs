//! `thz-clean`: Residual, `/tmp`, build-cache, and orphan-binary cleaner.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use thz_kernel::{NodeKind, Vfs};

/// Scan (or clean when `dry_run == false`) `/tmp`, locally built `*-built.thzpkg`
/// caches, `.bak`/`.old` logs, and report untracked binaries in `/usr/local/bin`.
pub fn run_clean(vfs: &mut Vfs, dry_run: bool, now_ms: u64) -> String {
    let mut targets: Vec<(String, usize, &'static str)> = Vec::new();

    if let Ok(entries) = vfs.readdir("/tmp") {
        for e in entries {
            let p = format!("/tmp/{}", e.name);
            targets.push((p, e.size, "tmp"));
        }
    }
    if let Ok(entries) = vfs.readdir("/var/cache/thzpkg") {
        for e in entries {
            if e.kind == NodeKind::File && e.name.ends_with("-built.thzpkg") {
                targets.push((format!("/var/cache/thzpkg/{}", e.name), e.size, "build-cache"));
            }
        }
    }
    if let Ok(entries) = vfs.readdir("/var/log") {
        for e in entries {
            if e.kind == NodeKind::File && (e.name.ends_with(".old") || e.name.ends_with(".bak")) {
                targets.push((format!("/var/log/{}", e.name), e.size, "old-log"));
            }
        }
    }

    // Cross-check /usr/local/bin against installed package metadata
    let mut owned_bins = Vec::new();
    for pkg in thz_pkg::list_installed(vfs) {
        for f in pkg.files {
            owned_bins.push(f);
        }
    }
    let mut orphan_bins = Vec::new();
    if let Ok(entries) = vfs.readdir("/usr/local/bin") {
        for e in entries {
            if e.kind == NodeKind::File {
                let p = format!("/usr/local/bin/{}", e.name);
                if !owned_bins.contains(&p) {
                    orphan_bins.push(p);
                }
            }
        }
    }

    let total_bytes: usize = targets.iter().map(|(_, sz, _)| *sz).sum();
    let mut out = format!(
        "=== THZ-BSD Cleaner ({}) ===\n",
        if dry_run { "DRY-RUN SCAN" } else { "CLEAN" }
    );
    if targets.is_empty() {
        out.push_str("No temporary files or stale build caches found.\n");
    } else {
        for (path, sz, cat) in &targets {
            if !dry_run {
                let _ = vfs.remove_recursive(path, now_ms);
            }
            out.push_str(&format!(
                "  [{}] {:<11} {} ({} B)\n",
                if dry_run { "FOUND" } else { "REMOVED" },
                cat,
                path,
                sz
            ));
        }
        out.push_str(&format!(
            "Summary: {} item(s), {} bytes {}.\n",
            targets.len(),
            total_bytes,
            if dry_run { "reclaimable" } else { "freed" }
        ));
    }

    if !orphan_bins.is_empty() {
        out.push_str(&format!("Untracked /usr/local/bin entries ({}):\n", orphan_bins.len()));
        for b in orphan_bins {
            out.push_str(&format!("  - {}\n", b));
        }
    }
    out
}
