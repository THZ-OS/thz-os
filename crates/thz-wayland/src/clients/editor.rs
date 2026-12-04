//! `thz-edit`: Graphical BSD VFS text editor (`wl_shm`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::{keycode, KeyEvent};
use thz_kernel::fb::Color;
use thz_kernel::font::{GLYPH_H, GLYPH_W};
use thz_kernel::{Kernel, Vfs};
use thz_lang::{classify_line_spans, HighlightKind, ThzHost};

use super::ClientAction;
use crate::protocol::WlShmPool;

pub struct EditorClient {
    pub file_path: String,
    pub lines: Vec<String>,
    pub cur_row: usize,
    pub cur_col: usize,
    pub scroll_y: usize,
    pub modified: bool,
    pub status_msg: String,
}

impl EditorClient {
    pub fn open(path: &str, kernel: &Kernel) -> Self {
        let content = kernel
            .vfs
            .read_file(path)
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        Self {
            file_path: path.to_string(),
            lines,
            cur_row: 0,
            cur_col: 0,
            scroll_y: 0,
            modified: false,
            status_msg: "Ctrl+S or click [Save] to write to VFS".into(),
        }
    }

    pub fn save(&mut self, kernel: &mut Kernel) {
        let content = self.lines.join("\n") + "\n";
        let ts = kernel.epoch_secs() * 1000;
        match kernel.vfs.write_file(&self.file_path, content.as_bytes(), 0o644, ts) {
            Ok(_) => {
                self.modified = false;
                self.status_msg = format!("Saved {} ({} bytes)", self.file_path, content.len());
            }
            Err(e) => {
                self.status_msg = format!("Save error: {}", e);
            }
        }
    }

    pub fn run_thz_buffer(&mut self, kernel: &mut Kernel) {
        self.save(kernel);
        let src = self.lines.join("\n") + "\n";
        let budget = kernel.guardian.lang_step_budget();
        let ts = kernel.epoch_secs() * 1000;
        struct EditorHost<'a>(&'a mut Kernel);
        impl<'a> ThzHost for EditorHost<'a> {
            fn read_file(&mut self, path: &str) -> Result<String, String> {
                let abs = Vfs::normalize_path("/home/root", path);
                self.0.vfs.read_file(&abs).map(|b| String::from_utf8_lossy(&b).to_string()).map_err(|e| format!("{}", e))
            }
            fn write_file(&mut self, path: &str, data: &str) -> Result<usize, String> {
                let abs = Vfs::normalize_path("/home/root", path);
                let t = self.0.epoch_secs() * 1000;
                self.0.vfs.write_file(&abs, data.as_bytes(), 0o644, t).map(|_| data.len()).map_err(|e| format!("{}", e))
            }
            fn file_exists(&self, path: &str) -> bool {
                self.0.vfs.stat(&Vfs::normalize_path("/home/root", path)).is_ok()
            }
            fn sha256_hex(&self, text: &str) -> String {
                thz_forensics::sha256_hex(text.as_bytes())
            }
            fn sysctl_get(&self, key: &str) -> Option<String> {
                self.0.sysctl.get(key).ok().map(|s| s.to_string())
            }
            fn uptime_secs(&self) -> u64 {
                self.0.uptime_secs()
            }
        }
        let mut host = EditorHost(kernel);
        match thz_lang::run_source(&src, &mut host, budget) {
            Ok(rep) => {
                let _ = kernel.vfs.mkdir_p("/tmp", 0o755, ts);
                let _ = kernel.vfs.write_file("/tmp/thz_last_run.log", rep.output.as_bytes(), 0o644, ts);
                let first = rep.output.lines().find(|l| !l.trim().is_empty()).unwrap_or("OK");
                self.status_msg = format!("Run OK ({} steps): {}", rep.steps_executed, first);
            }
            Err(e) => {
                self.status_msg = format!("THZ Err: {}", e);
            }
        }
    }

    pub fn paste_text(&mut self, text: &str) {
        for c in text.chars() {
            if c == '\n' {
                self.insert_newline();
            } else if !c.is_control() {
                self.insert_char(c);
            }
        }
    }

    pub fn handle_click(&mut self, lx: i32, ly: i32, kernel: &mut Kernel) -> ClientAction {
        if ly < 30 && (8..72).contains(&lx) {
            self.save(kernel);
            return ClientAction::None;
        }
        if self.file_path.ends_with(".thz") && ly < 30 && (80..164).contains(&lx) {
            self.run_thz_buffer(kernel);
            return ClientAction::None;
        }
        if ly >= 34 {
            let row = self.scroll_y + ((ly - 34) / (GLYPH_H as i32)) as usize;
            if row < self.lines.len() {
                self.cur_row = row;
                let col = ((lx - 44).max(0) / (GLYPH_W as i32)) as usize;
                self.cur_col = col.min(self.lines[row].chars().count());
            }
        }
        ClientAction::None
    }

    pub fn handle_key(&mut self, ev: KeyEvent, kernel: &mut Kernel) -> ClientAction {
        if !ev.pressed {
            return ClientAction::None;
        }
        if ev.has_ctrl() && ev.ch.map(|c| c.to_ascii_lowercase()) == Some('s') {
            self.save(kernel);
            return ClientAction::None;
        }
        if self.file_path.ends_with(".thz") && ev.has_ctrl() && ev.ch.map(|c| c.to_ascii_lowercase()) == Some('r') {
            self.run_thz_buffer(kernel);
            return ClientAction::None;
        }
        match ev.keycode {
            keycode::UP => {
                if self.cur_row > 0 {
                    self.cur_row -= 1;
                    self.cur_col = self.cur_col.min(self.lines[self.cur_row].chars().count());
                }
            }
            keycode::DOWN => {
                if self.cur_row + 1 < self.lines.len() {
                    self.cur_row += 1;
                    self.cur_col = self.cur_col.min(self.lines[self.cur_row].chars().count());
                }
            }
            keycode::LEFT => {
                if self.cur_col > 0 {
                    self.cur_col -= 1;
                }
            }
            keycode::RIGHT => {
                let len = self.lines[self.cur_row].chars().count();
                if self.cur_col < len {
                    self.cur_col += 1;
                }
            }
            keycode::ENTER => self.insert_newline(),
            keycode::BACKSPACE => {
                if self.cur_col > 0 {
                    let mut chars: Vec<char> = self.lines[self.cur_row].chars().collect();
                    chars.remove(self.cur_col - 1);
                    self.lines[self.cur_row] = chars.into_iter().collect();
                    self.cur_col -= 1;
                    self.modified = true;
                } else if self.cur_row > 0 {
                    let cur_line = self.lines.remove(self.cur_row);
                    self.cur_row -= 1;
                    self.cur_col = self.lines[self.cur_row].chars().count();
                    self.lines[self.cur_row].push_str(&cur_line);
                    self.modified = true;
                }
            }
            _ => {
                if let Some(c) = ev.ch {
                    if !c.is_control() {
                        self.insert_char(c);
                    }
                }
            }
        }
        ClientAction::None
    }

    fn insert_char(&mut self, c: char) {
        let mut chars: Vec<char> = self.lines[self.cur_row].chars().collect();
        let pos = self.cur_col.min(chars.len());
        chars.insert(pos, c);
        self.lines[self.cur_row] = chars.into_iter().collect();
        self.cur_col = pos + 1;
        self.modified = true;
    }

    fn insert_newline(&mut self) {
        let chars: Vec<char> = self.lines[self.cur_row].chars().collect();
        let pos = self.cur_col.min(chars.len());
        let left: String = chars[..pos].iter().collect();
        let right: String = chars[pos..].iter().collect();
        self.lines[self.cur_row] = left;
        self.cur_row += 1;
        self.lines.insert(self.cur_row, right);
        self.cur_col = 0;
        self.modified = true;
    }

    pub fn render(&mut self, pool: &mut WlShmPool, focused: bool) {
        pool.fill(Color::rgb(22, 26, 34));
        // Toolbar
        pool.fill_rect(0, 0, pool.width as i32, 30, Color::rgb(34, 41, 54));
        pool.fill_rect(8, 4, 64, 22, Color::rgb(52, 108, 72));
        pool.draw_text(16, 7, "[Save]", Color::rgb(240, 248, 240), None);
        let is_thz = self.file_path.ends_with(".thz");
        let path_x = if is_thz {
            pool.fill_rect(80, 4, 84, 22, Color::rgb(52, 92, 148));
            pool.draw_text(86, 7, "[Run .thz]", Color::rgb(240, 246, 255), None);
            174
        } else {
            84
        };
        pool.draw_text(path_x, 7, &self.file_path, Color::rgb(218, 178, 86), None);

        let visible_rows = ((pool.height as i32 - 54) / GLYPH_H as i32).max(1) as usize;
        if self.cur_row < self.scroll_y {
            self.scroll_y = self.cur_row;
        } else if self.cur_row >= self.scroll_y + visible_rows {
            self.scroll_y = self.cur_row + 1 - visible_rows;
        }

        // Line number gutter
        pool.fill_rect(0, 30, 38, pool.height as i32 - 52, Color::rgb(28, 33, 42));

        for i in 0..visible_rows {
            let row_idx = self.scroll_y + i;
            if row_idx >= self.lines.len() {
                break;
            }
            let py = 34 + (i as i32) * (GLYPH_H as i32);
            let ln = format!("{:>3}", row_idx + 1);
            pool.draw_text(6, py, &ln, Color::rgb(110, 124, 145), None);
            if is_thz {
                let spans = classify_line_spans(&self.lines[row_idx]);
                for (ci, ch) in self.lines[row_idx].chars().enumerate() {
                    let col = match spans.get(ci).copied().unwrap_or(HighlightKind::Default) {
                        HighlightKind::Comment => Color::rgb(112, 148, 122),
                        HighlightKind::String => Color::rgb(232, 198, 108),
                        HighlightKind::Number => Color::rgb(238, 152, 98),
                        HighlightKind::Keyword => Color::rgb(118, 196, 248),
                        HighlightKind::Contract => Color::rgb(218, 140, 242),
                        HighlightKind::Type => Color::rgb(104, 224, 196),
                        HighlightKind::Builtin => Color::rgb(244, 176, 118),
                        HighlightKind::Default => Color::rgb(226, 232, 240),
                    };
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    pool.draw_text(44 + (ci as i32) * (GLYPH_W as i32), py, s, col, None);
                }
            } else {
                pool.draw_text(44, py, &self.lines[row_idx], Color::rgb(226, 232, 240), None);
            }

            if focused && row_idx == self.cur_row {
                let cx = 44 + (self.cur_col as i32) * (GLYPH_W as i32);
                pool.fill_rect(cx, py, 2, GLYPH_H as i32, Color::rgb(130, 220, 142));
            }
        }

        // Status bar
        let sy = pool.height as i32 - 22;
        pool.fill_rect(0, sy, pool.width as i32, 22, Color::rgb(30, 36, 46));
        let st = format!("Ln {}, Col {} | {}", self.cur_row + 1, self.cur_col + 1, self.status_msg);
        pool.draw_text(8, sy + 3, &st, Color::rgb(165, 178, 196), None);
    }
}
