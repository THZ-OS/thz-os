//! `thz-escpos`: Thermal Receipt Simulator & UART/COM1 ESC/POS Emitter (`wl_shm`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use thz_abi::{keycode, KeyEvent};
use thz_escpos::{
    build_custody_ticket, build_selftest_ticket, parse_escpos, Align, ReceiptItem,
};
use thz_kernel::fb::Color;
use thz_kernel::Kernel;

use super::ClientAction;
use crate::protocol::WlShmPool;

pub struct EscPosClient {
    pub raw_stream: Vec<u8>,
    pub items: Vec<ReceiptItem>,
    pub scroll: usize,
    pub status: String,
}

impl EscPosClient {
    pub fn open(kernel: &Kernel) -> Self {
        let mut c = Self {
            raw_stream: Vec::new(),
            items: Vec::new(),
            scroll: 0,
            status: "Ready".into(),
        };
        c.reload_spool(kernel);
        c
    }

    pub fn reload_spool(&mut self, kernel: &Kernel) {
        if let Ok(bytes) = kernel.vfs.read_file("/var/spool/escpos/last.escpos") {
            self.items = parse_escpos(&bytes);
            self.status = format!("Loaded {} B ({} items)", bytes.len(), self.items.len());
            self.raw_stream = bytes;
        } else {
            let bytes = build_selftest_ticket(&kernel.boot_info.arch, "1.0-RELEASE");
            self.items = parse_escpos(&bytes);
            self.status = format!("Generated self-test ({} B)", bytes.len());
            self.raw_stream = bytes;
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
        let ts = kernel.epoch_secs() * 1000;
        if (4..28).contains(&ly) {
            if (8..96).contains(&lx) {
                let bytes = build_selftest_ticket(&kernel.boot_info.arch, "1.0-RELEASE");
                let _ = kernel.vfs.mkdir_p("/var/spool/escpos", 0o755, ts);
                let _ = kernel.vfs.write_file("/var/spool/escpos/last.escpos", &bytes, 0o644, ts);
                self.items = parse_escpos(&bytes);
                self.raw_stream = bytes;
                self.scroll = 0;
                self.status = format!("Self-test spooled ({} B)", self.raw_stream.len());
            } else if (102..226).contains(&lx) {
                let targets = alloc::vec![String::from("/etc")];
                let case_id = format!("CASE-{}", kernel.epoch_secs());
                let (_, merkle, cnt) = thz_forensics::generate_custody_markdown(kernel, &targets, &case_id)
                    .unwrap_or_else(|_| (String::new(), thz_forensics::sha256_hex(b"empty"), 0));
                let bytes = build_custody_ticket(&case_id, &merkle, cnt, kernel.epoch_secs());
                let _ = kernel.vfs.mkdir_p("/var/spool/escpos", 0o755, ts);
                let _ = kernel.vfs.write_file("/var/spool/escpos/last.escpos", &bytes, 0o644, ts);
                self.items = parse_escpos(&bytes);
                self.raw_stream = bytes;
                self.scroll = 0;
                self.status = format!("Custody ticket spooled ({} B)", self.raw_stream.len());
            } else if (232..326).contains(&lx) {
                for &b in &self.raw_stream {
                    if kernel.serial_out.len() >= 16_384 {
                        kernel.serial_out.pop_front();
                    }
                    kernel.serial_out.push_back(b);
                }
                self.status = format!("Sent {} B to UART0/COM1", self.raw_stream.len());
            }
        }
        ClientAction::None
    }

    pub fn render(&mut self, pool: &mut WlShmPool, _kernel: &Kernel) {
        pool.fill(Color::rgb(26, 30, 38));
        // Toolbar
        pool.fill_rect(0, 0, pool.width as i32, 32, Color::rgb(34, 42, 56));
        for (x, bw, lbl, bg) in [
            (8, 88, "[Self-Test]", Color::rgb(46, 78, 122)),
            (102, 124, "[Custody Tkt]", Color::rgb(52, 102, 74)),
            (232, 94, "[Send UART]", Color::rgb(138, 76, 48)),
        ] {
            if x + bw <= pool.width as i32 - 4 {
                pool.fill_rect(x, 4, bw, 24, bg);
                pool.draw_text(x + 8, 8, lbl, Color::rgb(240, 246, 252), None);
            }
        }

        // Paper roll
        let paper_w = (pool.width as i32 - 48).clamp(240, 320);
        let paper_x = ((pool.width as i32) - paper_w) / 2;
        let paper_y = 42;
        let paper_h = (pool.height as i32 - 72).max(120);
        let paper_col = Color::rgb(246, 243, 234);
        let ink_col = Color::rgb(22, 24, 30);
        pool.fill_rect(paper_x, paper_y, paper_w, paper_h, paper_col);
        pool.stroke_rect(paper_x, paper_y, paper_w, paper_h, Color::rgb(180, 174, 160));

        let mut cy = paper_y + 12;
        let max_y = paper_y + paper_h - 10;

        for item in self.items.iter().skip(self.scroll) {
            if cy >= max_y {
                break;
            }
            match item {
                ReceiptItem::Line { text, align, bold, double_h, .. } => {
                    let tx_w = (text.chars().count() as i32) * 8;
                    let tx = match align {
                        Align::Left => paper_x + 12,
                        Align::Center => paper_x + ((paper_w - tx_w) / 2).max(8),
                        Align::Right => paper_x + (paper_w - tx_w - 12).max(8),
                    };
                    let col = if *bold { Color::rgb(10, 12, 18) } else { ink_col };
                    pool.draw_text(tx, cy, text, col, None);
                    if *bold {
                        pool.draw_text(tx + 1, cy, text, col, None);
                    }
                    cy += if *double_h { 22 } else { 17 };
                }
                ReceiptItem::Raster { width, height, bits } => {
                    let scale = 2i32;
                    let rw = (*width as i32) * scale;
                    let rx = paper_x + ((paper_w - rw) / 2).max(8);
                    let xb = ((*width as usize) + 7) / 8;
                    for r in 0..(*height as usize) {
                        for c in 0..(*width as usize) {
                            let byte = bits.get(r * xb + (c / 8)).copied().unwrap_or(0);
                            if (byte & (0x80 >> (c & 7))) != 0 {
                                pool.fill_rect(rx + (c as i32) * scale, cy + (r as i32) * scale, scale, scale, ink_col);
                            }
                        }
                    }
                    cy += (*height as i32) * scale + 6;
                }
                ReceiptItem::Barcode { data } => {
                    let bw = (data.len() as i32 * 8).clamp(80, paper_w - 40);
                    let bx = paper_x + (paper_w - bw) / 2;
                    for (idx, &b) in data.as_bytes().iter().enumerate() {
                        for bit in 0..4 {
                            if ((b >> bit) & 1) != 0 {
                                let x = bx + (idx as i32) * 8 + bit * 2;
                                if x + 2 < paper_x + paper_w - 8 {
                                    pool.fill_rect(x, cy, 2, 22, ink_col);
                                }
                            }
                        }
                    }
                    cy += 25;
                    let tx_w = (data.len() as i32) * 8;
                    pool.draw_text(paper_x + (paper_w - tx_w) / 2, cy, data, ink_col, None);
                    cy += 18;
                }
                ReceiptItem::Feed(n) => cy += (*n as i32) * 10,
                ReceiptItem::Cut => {
                    for x in (paper_x + 4..paper_x + paper_w - 8).step_by(8) {
                        pool.fill_rect(x, cy + 4, 4, 2, Color::rgb(130, 126, 118));
                    }
                    cy += 12;
                }
            }
        }

        // Status bar
        let sy = pool.height as i32 - 22;
        pool.fill_rect(0, sy, pool.width as i32, 22, Color::rgb(24, 28, 36));
        pool.draw_text(10, sy + 3, &self.status, Color::rgb(175, 192, 214), None);
    }
}
