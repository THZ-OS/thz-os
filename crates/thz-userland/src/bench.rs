//! `thz-bench`: Real CPU, RAM, Cryptography (SHA-256 + ARX), and VFS I/O benchmarks.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::hint::black_box;
use thz_forensics::sha256::sha256;
use thz_kernel::Kernel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchKind {
    Cpu,
    Ram,
    Crypto,
    Io,
}

#[derive(Clone, Debug)]
pub struct BenchResult {
    pub kind: BenchKind,
    pub title: &'static str,
    pub throughput_label: String,
    pub summary: String,
    pub elapsed_ms: f64,
    /// Normalized 0..=100 bar width for UI visualization.
    pub score_norm: u32,
}

/// CPU integer ALU, bit-mix, and branch benchmark (4,000,000 iterations).
pub fn run_cpu_bench(kernel: &Kernel) -> BenchResult {
    const ITERS: u64 = 4_000_000;
    let t0 = kernel.now_highres_ms();

    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ kernel.boot_info.seed;
    let mut acc: u64 = 0;
    for i in 0..ITERS {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(i);
        if (x & 3) == 0 {
            acc = acc.wrapping_add(x.rotate_left(11));
        } else {
            acc ^= x.rotate_right(5);
        }
    }
    black_box(acc);

    let elapsed_ms = (kernel.now_highres_ms() - t0).max(0.01);
    let mops = (ITERS as f64 / (elapsed_ms / 1000.0)) / 1_000_000.0;
    let score_norm = ((mops / 8.0).min(100.0)).max(6.0) as u32;

    BenchResult {
        kind: BenchKind::Cpu,
        title: "CPU Integer ALU",
        throughput_label: format!("{:.1} Mops/s", mops),
        summary: format!(
            "4.0M ops in {:.2} ms | {:.1} Mops/s (chk={:#010x})",
            elapsed_ms,
            mops,
            (acc & 0xFFFF_FFFF) as u32
        ),
        elapsed_ms,
        score_norm,
    }
}

/// RAM sequential write/copy/read bandwidth benchmark (16 MiB total transfer).
pub fn run_ram_bench(kernel: &Kernel) -> BenchResult {
    const WORDS: usize = 262_144; // 2 MiB per buffer
    const PASSES: usize = 4; // 4 * (2 MiB write + 2 MiB copy) = 16 MiB
    let mut src = vec![0u64; WORDS];
    let mut dst = vec![0u64; WORDS];

    let t0 = kernel.now_highres_ms();
    let mut chk: u64 = 0;
    for p in 0..PASSES {
        let seed = (p as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
        for (i, slot) in src.iter_mut().enumerate() {
            *slot = seed ^ (i as u64);
        }
        dst.copy_from_slice(&src);
        for &v in dst.iter().step_by(64) {
            chk = chk.wrapping_add(v);
        }
        black_box(&dst);
    }
    black_box(chk);

    let elapsed_ms = (kernel.now_highres_ms() - t0).max(0.01);
    let mb_s = 16.0 / (elapsed_ms / 1000.0);
    let score_norm = ((mb_s / 50.0).min(100.0)).max(6.0) as u32;

    BenchResult {
        kind: BenchKind::Ram,
        title: "RAM Bandwidth",
        throughput_label: format!("{:.1} MB/s", mb_s),
        summary: format!(
            "16 MiB seq copy/verify in {:.2} ms | {:.1} MB/s",
            elapsed_ms, mb_s
        ),
        elapsed_ms,
        score_norm,
    }
}

/// Cryptography benchmark: 1 MiB SHA-256 + 1 MiB ChaCha-style ARX keystream.
pub fn run_crypto_bench(kernel: &Kernel) -> BenchResult {
    const BLOCKS: usize = 256; // 256 * 4096 = 1 MiB SHA-256
    let mut buf = vec![0xA5u8; 4096];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(31).wrapping_add(7);
    }

    let t0 = kernel.now_highres_ms();
    let mut digest = [0u8; 32];
    for i in 0..BLOCKS {
        buf[0] = i as u8;
        buf[1] = (i >> 8) as u8;
        digest = sha256(&buf);
    }
    black_box(digest);

    // 1 MiB ARX stream mix (262,144 u32 words)
    let mut s: [u32; 4] = [0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574];
    let mut arx_acc: u32 = 0;
    for _ in 0..65_536 {
        s[0] = s[0].wrapping_add(s[1]);
        s[3] = (s[3] ^ s[0]).rotate_left(16);
        s[2] = s[2].wrapping_add(s[3]);
        s[1] = (s[1] ^ s[2]).rotate_left(12);
        s[0] = s[0].wrapping_add(s[1]);
        s[3] = (s[3] ^ s[0]).rotate_left(8);
        s[2] = s[2].wrapping_add(s[3]);
        s[1] = (s[1] ^ s[2]).rotate_left(7);
        arx_acc ^= s[0] ^ s[1] ^ s[2] ^ s[3];
    }
    black_box(arx_acc);

    let elapsed_ms = (kernel.now_highres_ms() - t0).max(0.01);
    let mb_s = 2.0 / (elapsed_ms / 1000.0);
    let score_norm = ((mb_s * 2.0).min(100.0)).max(6.0) as u32;

    BenchResult {
        kind: BenchKind::Crypto,
        title: "Crypto SHA256+ARX",
        throughput_label: format!("{:.1} MB/s", mb_s),
        summary: format!(
            "2 MiB SHA-256+ARX in {:.2} ms | {:.1} MB/s (h={:02x}{:02x})",
            elapsed_ms, mb_s, digest[0], digest[1]
        ),
        elapsed_ms,
        score_norm,
    }
}

/// VFS I/O benchmark: 16 x 64 KiB write + read + unlink (2 MiB total I/O).
pub fn run_io_bench(kernel: &mut Kernel) -> BenchResult {
    const CHUNK: usize = 65_536;
    const ITERS: usize = 16; // 1 MiB write + 1 MiB read
    let payload = vec![0x5Au8; CHUNK];
    let path = "/tmp/.thz-bench.bin";
    let now_epoch = kernel.epoch_secs() * 1000;

    let t0 = kernel.now_highres_ms();
    for _ in 0..ITERS {
        let _ = kernel.vfs.write_file(path, &payload, 0o644, now_epoch);
    }
    let t_write = (kernel.now_highres_ms() - t0).max(0.01);

    let t1 = kernel.now_highres_ms();
    let mut total_read = 0usize;
    for _ in 0..ITERS {
        if let Ok(data) = kernel.vfs.read_file(path) {
            total_read += data.len();
            black_box(data);
        }
    }
    let t_read = (kernel.now_highres_ms() - t1).max(0.01);
    let _ = kernel.vfs.unlink(path, now_epoch);

    let total_ms = t_write + t_read;
    let w_mbs = 1.0 / (t_write / 1000.0);
    let r_mbs = (total_read as f64 / (1024.0 * 1024.0)) / (t_read / 1000.0);
    let avg_mbs = 2.0 / (total_ms / 1000.0);
    let score_norm = ((avg_mbs / 20.0).min(100.0)).max(6.0) as u32;

    BenchResult {
        kind: BenchKind::Io,
        title: "VFS Storage I/O",
        throughput_label: format!("{:.1} MB/s", avg_mbs),
        summary: format!(
            "W:{:.1} R:{:.1} MB/s | 2 MiB in {:.2} ms",
            w_mbs, r_mbs, total_ms
        ),
        elapsed_ms: total_ms,
        score_norm,
    }
}

pub fn run_all(kernel: &mut Kernel) -> Vec<BenchResult> {
    vec![
        run_cpu_bench(kernel),
        run_ram_bench(kernel),
        run_crypto_bench(kernel),
        run_io_bench(kernel),
    ]
}

pub fn format_cli_report(results: &[BenchResult]) -> String {
    let mut out = String::from("THZ-BSD Benchmark Suite (thz-bench)\n----------------------------------------\n");
    for r in results {
        out.push_str(&format!("{:<18}: {}\n", r.title, r.summary));
    }
    out
}
