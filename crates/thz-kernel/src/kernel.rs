//! Core THZ-BSD Kernel: coordinates `Framebuffer`, `Vfs`, `SysctlMib`,
//! `ProcessTable`, `VtConsole`s (`ttyv0`..`ttyv3`), `dmesg`, UART0 serial,
//! and host-driven monotonic/epoch time.

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::{BootInfo, Errno, Syscall};

use crate::fb::Framebuffer;
use crate::guardian::CpuGuardian;
use crate::proc::ProcessTable;
use crate::sysctl::SysctlMib;
use crate::vfs::Vfs;
use crate::vt::VtConsole;

pub struct Kernel {
    pub fb: Framebuffer,
    pub vfs: Vfs,
    pub sysctl: SysctlMib,
    pub procs: ProcessTable,
    pub vts: Vec<VtConsole>,
    pub active_vt: usize,
    pub dmesg_buf: Vec<String>,
    pub serial_out: VecDeque<u8>,
    pub syscalls_total: u64,
    pub boot_info: BootInfo,
    pub boot_ms: f64,
    pub now_ms: f64,
    pub rng_state: u64,
    pub wayland_active: bool,
    pub wayland_clients: u32,
    pub clock_fn: Option<fn() -> f64>,
    pub guardian: CpuGuardian,
}

impl Kernel {
    pub fn boot(boot_info: BootInfo, now_ms: f64) -> Self {
        let fb = Framebuffer::new(boot_info.fb_width, boot_info.fb_height);
        let vfs = Vfs::new(boot_info.epoch_ms);
        let mut sysctl = SysctlMib::new(
            boot_info.fb_width,
            boot_info.fb_height,
            boot_info.phys_mem_kb,
        );
        let procs = ProcessTable::new();
        sysctl.set_kernel("kern.nproc", &procs.count().to_string());
        sysctl.set_kernel("kern.boottime", &format!("{}", boot_info.epoch_ms / 1000));
        let caps = thz_arch::CpuArch::from_name(&boot_info.arch).capabilities();
        sysctl.set_kernel("hw.machine", &boot_info.arch);
        sysctl.set_kernel("hw.arch_tier", caps.name);
        sysctl.set_kernel("hw.word_bits", &format!("{}", caps.word_bits));
        sysctl.set_kernel("hw.min_ram_kb", &format!("{}", caps.min_ram_kb));
        sysctl.set_kernel(
            "hw.legacy_compat",
            "i386,i486,i586,i686,amd64,arm32,arm64,wasm32",
        );
        sysctl.set_kernel(
            "hw.model",
            &format!("THZ-BSD {} Processor ({})", boot_info.arch, boot_info.platform),
        );
        sysctl.set_kernel(
            "kern.version",
            &format!("THZ-BSD 1.0-RELEASE #0: {}-thz-kernel", boot_info.arch),
        );

        let vts = (0..4)
            .map(|id| VtConsole::new(id, boot_info.fb_width, boot_info.fb_height))
            .collect();

        let mut k = Self {
            fb,
            vfs,
            sysctl,
            procs,
            vts,
            active_vt: 0,
            dmesg_buf: Vec::new(),
            serial_out: VecDeque::new(),
            syscalls_total: 0,
            boot_ms: now_ms,
            now_ms,
            rng_state: boot_info.seed ^ 0x9E37_79B9_7F4A_7C15,
            wayland_active: false,
            wayland_clients: 0,
            clock_fn: None,
            guardian: CpuGuardian::new(),
            boot_info,
        };

        k.log_dmesg(&format!(
            "THZ-BSD 1.0-RELEASE #0: {}-thz-kernel ({})",
            k.boot_info.arch, k.boot_info.platform
        ));
        k.log_dmesg(&format!(
            "CPU: THZ-BSD {} ({}) seed={:#x}",
            k.boot_info.arch, k.boot_info.platform, k.boot_info.seed
        ));
        k.log_dmesg(&format!(
            "real memory  = {} ({} MB)",
            (k.boot_info.phys_mem_kb as u64) * 1024,
            k.boot_info.phys_mem_kb / 1024
        ));
        k.log_dmesg(&format!(
            "fb0: <Software RGBA32 Framebuffer> {}x{}",
            k.fb.width, k.fb.height
        ));
        k.log_dmesg("vt0: <VGA 8x16 Virtual Terminal> 4 consoles (ttyv0..ttyv3)");
        k.log_dmesg("uart0: <WASM VMM Serial Console> at 115200 baud");
        k.log_dmesg("vfs: mounted ufs-mem on / (rw), devfs on /dev, procfs on /proc");
        k.sync_dynamic_proc_and_sysctl();
        k
    }

    pub fn tick(&mut self, now_ms: f64) {
        let prev = self.now_ms;
        self.now_ms = now_ms;
        let used_kb = (self.vfs.total_used_bytes() / 1024) as u32 + self.procs.total_mem_kb();
        self.guardian
            .on_tick(prev, now_ms, used_kb, self.boot_info.phys_mem_kb);
        self.procs.tick_all();
        self.sync_dynamic_proc_and_sysctl();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.fb.resize(width, height);
        for vt in &mut self.vts {
            vt.resize(width, height);
        }
        self.sysctl
            .set_kernel("machdep.fb.resolution", &format!("{}x{}", width, height));
    }

    pub fn record_syscall(&mut self, _sc: Syscall) {
        self.syscalls_total = self.syscalls_total.wrapping_add(1);
    }

    pub fn now_highres_ms(&self) -> f64 {
        if let Some(f) = self.clock_fn {
            f()
        } else {
            self.now_ms
        }
    }

    pub fn uptime_secs(&self) -> u64 {
        if self.now_ms <= self.boot_ms {
            0
        } else {
            ((self.now_ms - self.boot_ms) / 1000.0) as u64
        }
    }

    pub fn epoch_secs(&self) -> u64 {
        (self.boot_info.epoch_ms / 1000) + self.uptime_secs()
    }

    pub fn next_random_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    pub fn log_dmesg(&mut self, msg: &str) {
        let secs = self.uptime_secs();
        let line = format!("[{:>4}.000] {}", secs, msg);
        self.dmesg_buf.push(line.clone());
        if self.dmesg_buf.len() > 512 {
            self.dmesg_buf.remove(0);
        }
        self.write_serial(&format!("{}\r\n", line));
        let full = self.dmesg_buf.join("\n") + "\n";
        let _ = self
            .vfs
            .write_file("/var/log/dmesg", full.as_bytes(), 0o644, self.epoch_secs() * 1000);
    }

    pub fn write_serial(&mut self, text: &str) {
        for b in text.as_bytes() {
            if self.serial_out.len() >= 16_384 {
                self.serial_out.pop_front();
            }
            self.serial_out.push_back(*b);
        }
    }

    pub fn read_serial(&mut self, max_len: usize) -> Vec<u8> {
        let n = max_len.min(self.serial_out.len());
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            if let Some(b) = self.serial_out.pop_front() {
                out.push(b);
            }
        }
        out
    }

    pub fn sync_dynamic_proc_and_sysctl(&mut self) {
        let used_kb = (self.vfs.total_used_bytes() / 1024) as u32 + self.procs.total_mem_kb();
        let free_kb = self.boot_info.phys_mem_kb.saturating_sub(used_kb);
        self.sysctl
            .set_kernel("kern.nproc", &self.procs.count().to_string());
        self.sysctl
            .set_kernel("vm.stats.used_kb", &used_kb.to_string());
        self.sysctl
            .set_kernel("vm.stats.free_kb", &free_kb.to_string());
        self.sysctl
            .set_kernel("machdep.wayland.clients", &self.wayland_clients.to_string());
        self.sysctl.set_kernel(
            "kern.cpuguardian.enable",
            if self.guardian.enabled { "1" } else { "0" },
        );
        self.sysctl.set_kernel(
            "kern.cpuguardian.brake",
            if self.guardian.brake_active { "1" } else { "0" },
        );
        self.sysctl.set_kernel(
            "kern.cpuguardian.frame_ms",
            &format!("{:.2}", self.guardian.last_delta_ms),
        );
        self.sysctl.set_kernel(
            "kern.cpuguardian.events",
            &self.guardian.overload_events.to_string(),
        );

        let uptime = self.uptime_secs();
        let ts = self.epoch_secs() * 1000;
        let _ = self.vfs.write_file(
            "/proc/version",
            b"THZ-BSD 1.0-RELEASE #0: wasm32-thz-kernel (pure-rust)\n",
            0o444,
            ts,
        );
        let _ = self.vfs.write_file(
            "/proc/uptime",
            format!("{}.00 {}.00\n", uptime, uptime).as_bytes(),
            0o444,
            ts,
        );
        let _ = self.vfs.write_file(
            "/proc/meminfo",
            format!(
                "MemTotal:     {:>8} kB\nMemFree:      {:>8} kB\nMemUsed:      {:>8} kB\nVfsUsed:      {:>8} kB\n",
                self.boot_info.phys_mem_kb,
                free_kb,
                used_kb,
                self.vfs.total_used_bytes() / 1024
            )
            .as_bytes(),
            0o444,
            ts,
        );
        let _ = self.vfs.write_file(
            "/proc/cpuinfo",
            b"processor\t: 0\nvendor_id\t: THZ-BSD\nmodel name\t: THZ-WASM Virtual Processor\narch\t\t: wasm32\n",
            0o444,
            ts,
        );
        let mounts_txt: String = self
            .vfs
            .mounts
            .iter()
            .map(|m| format!("{} {} {} {} 0 0\n", m.source, m.target, m.fs_type, m.flags))
            .collect();
        let _ = self
            .vfs
            .write_file("/proc/mounts", mounts_txt.as_bytes(), 0o444, ts);
    }

    pub fn render_active_vt(&mut self) {
        let idx = self.active_vt.min(self.vts.len().saturating_sub(1));
        self.vts[idx].render_to_fb(&mut self.fb, 0, 0, true);
    }

    pub fn switch_vt(&mut self, idx: usize) -> Result<(), Errno> {
        if idx >= self.vts.len() {
            return Err(Errno::EINVAL);
        }
        self.active_vt = idx;
        self.fb.dirty = true;
        Ok(())
    }
}
