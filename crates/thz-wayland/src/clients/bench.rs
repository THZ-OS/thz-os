//! `thz-bench`: Graphical CPU, RAM, Crypto (SHA-256 + ARX), and VFS I/O benchmark suite (`wl_shm`).

use alloc::format;
use alloc::vec::Vec;
use thz_kernel::fb::Color;
use thz_kernel::Kernel;
use thz_userland::bench::{
    run_all, run_cpu_bench, run_crypto_bench, run_io_bench, run_ram_bench, BenchKind, BenchResult,
};

use crate::clients::ClientAction;
use crate::protocol::WlShmPool;

pub struct BenchClient {
    pub results: Vec<BenchResult>,
    pub last_action_note: &'static str,
}

impl BenchClient {
    pub fn new(kernel: &mut Kernel) -> Self {
        let results = run_all(kernel);
        Self {
            results,
            last_action_note: "Initial suite completed",
        }
    }

    fn update_single(&mut self, res: BenchResult) {
        if let Some(slot) = self.results.iter_mut().find(|r| r.kind == res.kind) {
            *slot = res;
        } else {
            self.results.push(res);
        }
    }

    pub fn handle_click(&mut self, lx: i32, ly: i32, kernel: &mut Kernel) -> ClientAction {
        if (38..62).contains(&ly) {
            if (14..94).contains(&lx) {
                self.results = run_all(kernel);
                self.last_action_note = "Ran full benchmark suite (CPU + RAM + Crypto + I/O)";
            } else if (102..162).contains(&lx) {
                self.update_single(run_cpu_bench(kernel));
                self.last_action_note = "CPU Integer ALU benchmark updated";
            } else if (170..230).contains(&lx) {
                self.update_single(run_ram_bench(kernel));
                self.last_action_note = "RAM Bandwidth benchmark updated";
            } else if (238..314).contains(&lx) {
                self.update_single(run_crypto_bench(kernel));
                self.last_action_note = "Crypto SHA-256 + ARX benchmark updated";
            } else if (322..382).contains(&lx) {
                self.update_single(run_io_bench(kernel));
                self.last_action_note = "VFS Storage I/O benchmark updated";
            }
        }
        ClientAction::None
    }

    pub fn render(&self, pool: &mut WlShmPool, kernel: &Kernel) {
        pool.fill(Color::rgb(18, 22, 31));
        pool.draw_text(
            14,
            12,
            "THZ-BSD Benchmark Suite (thz-bench)",
            Color::rgb(112, 220, 230),
            None,
        );

        let buttons = [
            (14, 80, "Run All", Color::rgb(46, 108, 178)),
            (102, 60, "CPU", Color::rgb(48, 72, 104)),
            (170, 60, "RAM", Color::rgb(48, 72, 104)),
            (238, 76, "Crypto", Color::rgb(48, 72, 104)),
            (322, 60, "I/O", Color::rgb(48, 72, 104)),
        ];
        for (bx, bw, lbl, bg) in buttons {
            pool.fill_rect(bx, 38, bw, 24, bg);
            pool.stroke_rect(bx, 38, bw, 24, Color::rgb(96, 128, 172));
            pool.draw_text(bx + 10, 42, lbl, Color::rgb(236, 244, 255), None);
        }

        let card_w = (pool.width as i32 - 28).max(200);
        let mut cy = 76;
        for res in &self.results {
            if cy + 62 > pool.height as i32 - 26 {
                break;
            }
            let bar_col = match res.kind {
                BenchKind::Cpu => Color::rgb(78, 162, 236),
                BenchKind::Ram => Color::rgb(228, 172, 68),
                BenchKind::Crypto => Color::rgb(82, 198, 134),
                BenchKind::Io => Color::rgb(166, 114, 224),
            };

            pool.fill_rect(14, cy, card_w, 56, Color::rgb(24, 30, 42));
            pool.stroke_rect(14, cy, card_w, 56, Color::rgb(52, 64, 86));

            pool.draw_text(22, cy + 7, res.title, Color::rgb(232, 240, 250), None);
            let tp_x = (14 + card_w - (res.throughput_label.len() as i32 * 8) - 10).max(200);
            pool.draw_text(tp_x, cy + 7, &res.throughput_label, bar_col, None);

            // Normalized throughput bar
            let bar_max = (card_w - 16).max(40);
            pool.fill_rect(22, cy + 25, bar_max, 8, Color::rgb(14, 18, 26));
            let fill_w = ((bar_max * res.score_norm as i32) / 100).max(6);
            pool.fill_rect(22, cy + 25, fill_w, 8, bar_col);

            pool.draw_text(22, cy + 38, &res.summary, Color::rgb(184, 198, 218), None);
            cy += 64;
        }

        let footer = format!(
            "{} | Arch: {}",
            self.last_action_note, kernel.boot_info.arch
        );
        pool.draw_text(
            14,
            (pool.height as i32 - 22).max(cy),
            &footer,
            Color::rgb(138, 156, 182),
            None,
        );
    }
}
