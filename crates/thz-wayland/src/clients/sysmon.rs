//! `thz-sysmon`: Live BSD kernel, sysctl & process monitor (`wl_shm`).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use thz_kernel::fb::Color;
use thz_kernel::Kernel;

use crate::protocol::WlShmPool;

pub struct SysmonClient {
    pub mem_history: Vec<u32>,
    pub last_sample_ms: f64,
}

impl SysmonClient {
    pub fn new() -> Self {
        Self {
            mem_history: vec![4; 48],
            last_sample_ms: 0.0,
        }
    }

    pub fn render(&mut self, pool: &mut WlShmPool, kernel: &Kernel, now_ms: f64) {
        if now_ms - self.last_sample_ms >= 500.0 {
            self.last_sample_ms = now_ms;
            let used_kb = kernel.sysctl.get("vm.stats.used_kb").ok().and_then(|s| s.parse::<u32>().ok()).unwrap_or(4096);
            let pct = ((used_kb * 100) / kernel.boot_info.phys_mem_kb.max(1)).min(100);
            self.mem_history.push(pct.max(4));
            if self.mem_history.len() > 48 {
                self.mem_history.remove(0);
            }
        }

        pool.fill(Color::rgb(20, 25, 34));
        pool.draw_text(14, 12, "THZ-BSD System Monitor (sysctl + proc)", Color::rgb(112, 220, 230), None);

        let ostype = kernel.sysctl.get("kern.ostype").unwrap_or("THZ-BSD");
        let rel = kernel.sysctl.get("kern.osrelease").unwrap_or("1.0-RELEASE");
        let used = kernel.sysctl.get("vm.stats.used_kb").unwrap_or("0");
        let free = kernel.sysctl.get("vm.stats.free_kb").unwrap_or("0");
        let clients = kernel.sysctl.get("machdep.wayland.clients").unwrap_or("0");

        pool.draw_text(
            14,
            38,
            &format!("OS: {} {} | Uptime: {}s", ostype, rel, kernel.uptime_secs()),
            Color::rgb(225, 230, 238),
            None,
        );
        pool.draw_text(
            14,
            58,
            &format!(
                "Procs: {} | Syscalls: {} | Wayland Clients: {}",
                kernel.procs.count(),
                kernel.syscalls_total,
                clients
            ),
            Color::rgb(160, 220, 170),
            None,
        );
        pool.draw_text(
            14,
            78,
            &format!("Memory: {} KB used / {} KB free", used, free),
            Color::rgb(236, 198, 96),
            None,
        );

        // Live memory graph box
        let gx = 14;
        let gy = 104;
        let gw = (pool.width as i32 - 28).max(100);
        let gh = 72;
        pool.fill_rect(gx, gy, gw, gh, Color::rgb(14, 18, 24));
        pool.stroke_rect(gx, gy, gw, gh, Color::rgb(62, 76, 98));
        let bar_w = (gw - 8) / (self.mem_history.len() as i32).max(1);
        for (i, &pct) in self.mem_history.iter().enumerate() {
            let bh = ((pct as i32) * (gh - 8)) / 100;
            let bx = gx + 4 + (i as i32) * bar_w;
            let by = gy + gh - 4 - bh;
            pool.fill_rect(bx, by, (bar_w - 1).max(2), bh.max(2), Color::rgb(82, 168, 238));
        }

        // Process table
        let mut py = 190;
        pool.draw_text(14, py, "PID   STAT  MEM_KB  TICKS  COMMAND", Color::rgb(140, 156, 180), None);
        py += 20;
        for p in kernel.procs.list() {
            if py + 18 > pool.height as i32 {
                break;
            }
            let row = format!(
                "{:<5} {:<5} {:<7} {:<6} {}",
                p.pid,
                p.state.code(),
                p.mem_kb,
                p.cpu_ticks,
                p.command
            );
            pool.draw_text(14, py, &row, Color::rgb(214, 220, 228), None);
            py += 18;
        }
    }
}
