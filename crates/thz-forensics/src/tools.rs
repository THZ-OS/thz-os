//! Forensic analysis utilities: `hexdump`, `strings`, `base64`, and VFS/OS triage.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use thz_kernel::{Kernel, NodeKind, Vfs};

use crate::sha256::sha256_hex;

pub fn hexdump(data: &[u8], max_bytes: usize) -> String {
    let slice = &data[..data.len().min(max_bytes)];
    let mut out = String::new();
    for (row_idx, chunk) in slice.chunks(16).enumerate() {
        let offset = row_idx * 16;
        out.push_str(&format!("{:08x}  ", offset));
        for i in 0..16 {
            if i < chunk.len() {
                out.push_str(&format!("{:02x} ", chunk[i]));
            } else {
                out.push_str("   ");
            }
            if i == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        for &b in chunk {
            let ch = if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push_str("|\n");
    }
    if data.len() > max_bytes {
        out.push_str(&format!("... ({} more bytes truncated)\n", data.len() - max_bytes));
    }
    out
}

pub fn extract_strings(data: &[u8], min_len: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for &b in data {
        if (0x20..=0x7E).contains(&b) || b == b'\t' {
            cur.push(b as char);
        } else {
            if cur.len() >= min_len {
                out.push(cur.clone());
            }
            cur.clear();
        }
    }
    if cur.len() >= min_len {
        out.push(cur);
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("invalid base64 length");
    }
    let mut out = Vec::new();
    for chunk in clean.chunks_exact(4) {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for i in 0..4 {
            let b = chunk[i];
            if b == b'=' {
                pad += 1;
                vals[i] = 0;
            } else if let Some(pos) = B64.iter().position(|&x| x == b) {
                vals[i] = pos as u32;
            } else {
                return Err("invalid base64 character");
            }
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push(((n >> 16) & 0xFF) as u8);
        if pad < 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if pad < 1 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub fn forensic_triage(kernel: &Kernel) -> String {
    let mut out = String::from("=== THZ-BSD Digital Forensics & Blue-Team Triage ===\n");
    out.push_str(&format!(
        "Arch: {} | Platform: {} | Uptime: {}s | Procs: {}\n",
        kernel.sysctl.get("hw.machine").unwrap_or("unknown"),
        kernel.boot_info.platform,
        kernel.uptime_secs(),
        kernel.procs.count()
    ));
    out.push_str(&format!(
        "IP Forwarding (sysctl net.inet.ip.forwarding): {}\n",
        kernel.sysctl.get("net.inet.ip.forwarding").unwrap_or("0")
    ));

    out.push_str("\n[1] Critical Config Integrity (SHA-256):\n");
    for path in ["/etc/rc", "/etc/passwd", "/etc/rc.conf", "/etc/thz-wm.conf"] {
        if let Ok(bytes) = kernel.vfs.read_file(path) {
            out.push_str(&format!("  {}  {}\n", &sha256_hex(&bytes)[..16], path));
        }
    }

    out.push_str("\n[2] Installed Packages (/var/db/thzpkg):\n");
    if let Ok(entries) = kernel.vfs.readdir("/var/db/thzpkg") {
        if entries.is_empty() {
            out.push_str("  (none)\n");
        } else {
            for e in entries {
                out.push_str(&format!("  - {}\n", e.name));
            }
        }
    }

    out.push_str("\n[3] Executables & Win32 Artifacts (/usr/local/bin + .wine):\n");
    list_dir_hashes(&kernel.vfs, "/usr/local/bin", &mut out);
    list_dir_hashes(&kernel.vfs, "/home/root/.wine/drive_c/windows/system32", &mut out);
    out
}

fn list_dir_hashes(vfs: &Vfs, dir: &str, out: &mut String) {
    if let Ok(entries) = vfs.readdir(dir) {
        for e in entries {
            if e.kind == NodeKind::File {
                let p = format!("{}/{}", dir, e.name);
                if let Ok(b) = vfs.read_file(&p) {
                    out.push_str(&format!("  {}  {:>6}B  {}\n", &sha256_hex(&b)[..16], b.len(), p));
                }
            }
        }
    }
}
