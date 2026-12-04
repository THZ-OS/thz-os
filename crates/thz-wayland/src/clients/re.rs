//! `thz-re`: Graphical Reverse Engineering & Binary Inspector (`wl_shm`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::{keycode, KeyEvent};
use thz_kernel::fb::Color;
use thz_kernel::Kernel;
use thz_re::{
    analyze_binary, disassemble_x86, entropy_bar, generate_recomp_stub, BinaryReport, DisasmLine,
};

use super::ClientAction;
use crate::protocol::WlShmPool;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReTab {
    Overview,
    Disasm,
    Recomp,
}

pub struct ReClient {
    pub target_path: String,
    pub data_len: usize,
    pub report: Option<BinaryReport>,
    pub insns: Vec<DisasmLine>,
    pub recomp_lines: Vec<String>,
    tab: ReTab,
    scroll: usize,
    status: String,
}

impl ReClient {
    pub fn open(path: &str, kernel: &Kernel) -> Self {
        let mut c = Self {
            target_path: path.to_string(),
            data_len: 0,
            report: None,
            insns: Vec::new(),
            recomp_lines: Vec::new(),
            tab: ReTab::Overview,
            scroll: 0,
            status: String::new(),
        };
        c.load_path(path, kernel);
        c
    }

    pub fn load_path(&mut self, path: &str, kernel: &Kernel) {
        self.target_path = path.to_string();
        self.scroll = 0;
        match kernel.vfs.read_file(path) {
            Ok(data) => {
                self.data_len = data.len();
                let rep = analyze_binary(&data);
                let start = rep.code_offset.min(data.len());
                let end = start.saturating_add(rep.code_size).min(data.len());
                let code = if start < end { &data[start..end] } else { &data[..] };
                let insns = disassemble_x86(code, rep.entry_point, rep.bits == 64, 64);
                let stub = generate_recomp_stub(path, &rep, &insns);
                self.recomp_lines = stub.lines().map(|s| s.to_string()).collect();
                self.insns = insns;
                self.report = Some(rep);
                self.status = format!("Loaded {} ({} bytes)", path, self.data_len);
            }
            Err(e) => {
                self.report = None;
                self.insns.clear();
                self.recomp_lines.clear();
                self.status = format!("Error loading {}: {}", path, e);
            }
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent) -> ClientAction {
        if !ev.pressed {
            return ClientAction::None;
        }
        match ev.keycode {
            keycode::UP => self.scroll = self.scroll.saturating_sub(1),
            keycode::DOWN => self.scroll = self.scroll.saturating_add(1),
            _ => {}
        }
        ClientAction::None
    }

    pub fn handle_click(&mut self, lx: i32, ly: i32, kernel: &mut Kernel) -> ClientAction {
        if (4..28).contains(&ly) {
            if (8..56).contains(&lx) {
                self.load_path("/usr/share/samples/probe.elf", kernel);
            } else if (62..118).contains(&lx) {
                self.load_path("/home/root/.wine/drive_c/windows/system32/hello.exe", kernel);
            } else if (124..180).contains(&lx) {
                self.load_path("/usr/share/samples/xenon_demo.xex", kernel);
            } else if (192..276).contains(&lx) {
                self.tab = ReTab::Overview;
                self.scroll = 0;
            } else if (282..378).contains(&lx) {
                self.tab = ReTab::Disasm;
                self.scroll = 0;
            } else if (384..456).contains(&lx) {
                self.tab = ReTab::Recomp;
                self.scroll = 0;
            } else if (462..546).contains(&lx) {
                let ts = kernel.epoch_secs() * 1000;
                let content = self.recomp_lines.join("\n") + "\n";
                match kernel.vfs.write_file("/home/root/recomp_stub.rs", content.as_bytes(), 0o644, ts) {
                    Ok(_) => self.status = "Saved /home/root/recomp_stub.rs".into(),
                    Err(e) => self.status = format!("Save failed: {}", e),
                }
            }
        }
        ClientAction::None
    }

    pub fn render(&mut self, pool: &mut WlShmPool, _kernel: &Kernel) {
        pool.fill(Color::rgb(18, 22, 30));
        // Toolbar
        pool.fill_rect(0, 0, pool.width as i32, 32, Color::rgb(30, 38, 52));
        for (x, bw, lbl, active) in [
            (8, 48, "[ELF]", self.target_path.ends_with(".elf")),
            (62, 56, "[PE32]", self.target_path.ends_with(".exe")),
            (124, 56, "[XEX2]", self.target_path.ends_with(".xex")),
            (192, 84, "Overview", self.tab == ReTab::Overview),
            (282, 96, "Disasm+Hex", self.tab == ReTab::Disasm),
            (384, 72, "Recomp", self.tab == ReTab::Recomp),
            (462, 84, "[Save .rs]", false),
        ] {
            if x + bw <= pool.width as i32 - 4 {
                let bg = if active { Color::rgb(58, 102, 158) } else { Color::rgb(42, 54, 74) };
                pool.fill_rect(x, 4, bw, 24, bg);
                pool.draw_text(x + 6, 8, lbl, Color::rgb(235, 242, 250), None);
            }
        }

        let Some(ref rep) = self.report else {
            pool.draw_text(14, 48, &self.status, Color::rgb(235, 110, 110), None);
            return;
        };

        pool.draw_text(
            14,
            40,
            &format!(
                "{} | {} ({}, {}-bit, {}) | Entry: {:#x} | Entropy: {:.2}",
                self.target_path,
                rep.format.name(),
                rep.arch,
                rep.bits,
                rep.endian,
                rep.entry_point,
                rep.overall_entropy
            ),
            Color::rgb(120, 220, 232),
            None,
        );

        let max_y = pool.height as i32 - 26;
        let mut py = 64;

        match self.tab {
            ReTab::Overview => {
                pool.draw_text(14, py, "SECTIONS & SHANNON ENTROPY:", Color::rgb(232, 198, 102), None);
                py += 20;
                for s in &rep.sections {
                    if py + 18 > max_y {
                        break;
                    }
                    let bar = entropy_bar(s.entropy, 12);
                    let col = if s.entropy >= 7.2 {
                        Color::rgb(240, 105, 95)
                    } else if s.entropy >= 5.5 {
                        Color::rgb(235, 200, 95)
                    } else {
                        Color::rgb(125, 215, 145)
                    };
                    pool.draw_text(
                        14,
                        py,
                        &format!(
                            "{:<11} {:#010x} sz={:<6} {:<3} {:.2} {}",
                            s.name, s.vaddr, s.size, s.flags, s.entropy, bar
                        ),
                        col,
                        None,
                    );
                    py += 18;
                }
                if !rep.imports.is_empty() && py + 22 <= max_y {
                    py += 6;
                    pool.draw_text(
                        14,
                        py,
                        &format!("Imports: {}", rep.imports.join(", ")),
                        Color::rgb(185, 210, 240),
                        None,
                    );
                }
            }
            ReTab::Disasm => {
                pool.draw_text(14, py, "ADDRESS     BYTES               INSTRUCTION", Color::rgb(150, 165, 190), None);
                py += 20;
                for insn in self.insns.iter().skip(self.scroll) {
                    if py + 18 > max_y {
                        break;
                    }
                    let col = if insn.branch_target.is_some() {
                        Color::rgb(240, 196, 98)
                    } else if insn.mnemonic == "ret" || insn.mnemonic == "syscall" {
                        Color::rgb(240, 120, 120)
                    } else {
                        Color::rgb(218, 226, 238)
                    };
                    pool.draw_text(
                        14,
                        py,
                        &format!("{:#010x}  {:<18}  {} {}", insn.addr, insn.bytes_hex, insn.mnemonic, insn.operands),
                        col,
                        None,
                    );
                    py += 18;
                }
            }
            ReTab::Recomp => {
                for line in self.recomp_lines.iter().skip(self.scroll) {
                    if py + 18 > max_y {
                        break;
                    }
                    pool.draw_text(14, py, line, Color::rgb(180, 228, 188), None);
                    py += 18;
                }
            }
        }

        // Status bar
        let sy = pool.height as i32 - 22;
        pool.fill_rect(0, sy, pool.width as i32, 22, Color::rgb(28, 34, 46));
        pool.draw_text(10, sy + 3, &format!("{} | Up/Down to scroll", self.status), Color::rgb(172, 186, 206), None);
    }
}
