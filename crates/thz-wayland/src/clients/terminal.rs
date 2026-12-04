//! `thz-term`: Wayland `wl_shm` VT100 terminal emulator connected to `/bin/sh`.

use alloc::format;
use alloc::string::String;
use thz_abi::{keycode, KeyEvent};
use thz_kernel::fb::Color;
use thz_kernel::font::{GLYPH_H, GLYPH_W};
use thz_kernel::vt::{ANSI_PALETTE, VtConsole};
use thz_kernel::Kernel;
use thz_userland::{ShellAction, ShellSession};

use super::ClientAction;
use crate::protocol::WlShmPool;

pub struct TerminalClient {
    pub vt: VtConsole,
    pub shell: ShellSession,
    pub input_line: String,
    pub history_idx: Option<usize>,
}

impl TerminalClient {
    pub fn new(width: u32, height: u32) -> Self {
        let mut vt = VtConsole::new(99, width.saturating_sub(12), height.saturating_sub(12));
        let shell = ShellSession::new();
        vt.write_str("\x1b[1;36mTHZ-BSD 1.0-RELEASE\x1b[0m (thz-term / wl_shm)\n");
        vt.write_str("Type \x1b[1;33mhelp\x1b[0m or \x1b[1;33mman thz-bsd\x1b[0m to get started.\n\n");
        vt.write_str(&format!("\x1b[1;32m{}\x1b[0m", shell.prompt()));
        Self {
            vt,
            shell,
            input_line: String::new(),
            history_idx: None,
        }
    }

    pub fn resize_for_surface(&mut self, width: u32, height: u32) {
        self.vt.resize(width.saturating_sub(12), height.saturating_sub(12));
    }

    pub fn handle_wheel(&mut self, wheel_y: i32) {
        if wheel_y < 0 {
            self.vt.scroll_up(3);
        } else if wheel_y > 0 {
            self.vt.scroll_down(3);
        }
    }

    pub fn paste_text(&mut self, text: &str, kernel: &mut Kernel) {
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' {
                let act = self.submit_line(kernel);
                let _ = act;
            } else if !ch.is_control() {
                self.input_line.push(ch);
                self.vt.write_char(ch);
            }
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent, kernel: &mut Kernel) -> ClientAction {
        if !ev.pressed {
            return ClientAction::None;
        }
        if ev.has_ctrl() {
            if let Some(c) = ev.ch {
                match c.to_ascii_lowercase() {
                    'c' => {
                        self.input_line.clear();
                        self.vt.write_str("^C\n");
                        self.vt.write_str(&format!("\x1b[1;32m{}\x1b[0m", self.shell.prompt()));
                        return ClientAction::None;
                    }
                    'l' => {
                        self.vt.clear();
                        self.vt.write_str(&format!("\x1b[1;32m{}\x1b[0m{}", self.shell.prompt(), self.input_line));
                        return ClientAction::None;
                    }
                    _ => {}
                }
            }
        }

        match ev.keycode {
            keycode::ENTER => self.submit_line(kernel),
            keycode::BACKSPACE => {
                if self.input_line.pop().is_some() {
                    self.vt.write_str("\x08 \x08");
                }
                ClientAction::None
            }
            keycode::UP => {
                if !self.shell.history.is_empty() {
                    let next_idx = match self.history_idx {
                        None => self.shell.history.len() - 1,
                        Some(i) => i.saturating_sub(1),
                    };
                    self.history_idx = Some(next_idx);
                    self.replace_input_line(self.shell.history[next_idx].clone());
                }
                ClientAction::None
            }
            keycode::DOWN => {
                if let Some(i) = self.history_idx {
                    if i + 1 < self.shell.history.len() {
                        self.history_idx = Some(i + 1);
                        self.replace_input_line(self.shell.history[i + 1].clone());
                    } else {
                        self.history_idx = None;
                        self.replace_input_line(String::new());
                    }
                }
                ClientAction::None
            }
            _ => {
                if let Some(c) = ev.ch {
                    if !c.is_control() {
                        self.vt.scroll_offset = 0;
                        self.input_line.push(c);
                        self.vt.write_char(c);
                    }
                }
                ClientAction::None
            }
        }
    }

    fn replace_input_line(&mut self, new_line: String) {
        for _ in 0..self.input_line.chars().count() {
            self.vt.write_str("\x08 \x08");
        }
        self.input_line = new_line;
        self.vt.write_str(&self.input_line);
    }

    fn submit_line(&mut self, kernel: &mut Kernel) -> ClientAction {
        let cmd = self.input_line.clone();
        self.input_line.clear();
        self.history_idx = None;
        self.vt.scroll_offset = 0;
        self.vt.write_char('\n');

        let res = self.shell.execute_line(&cmd, kernel);
        if !res.output.is_empty() {
            self.vt.write_str(&res.output);
            if !res.output.ends_with('\n') {
                self.vt.write_char('\n');
            }
        }
        self.vt.write_str(&format!("\x1b[1;32m{}\x1b[0m", self.shell.prompt()));

        match res.action {
            Some(ShellAction::LaunchApp(app)) => ClientAction::LaunchApp(app),
            Some(ShellAction::Reboot) => ClientAction::Reboot,
            Some(ShellAction::Halt) => ClientAction::Halt,
            _ => ClientAction::None,
        }
    }

    pub fn render(&mut self, pool: &mut WlShmPool, focused: bool) {
        self.resize_for_surface(pool.width, pool.height);
        pool.fill(Color::rgb(16, 20, 26));
        let ox = 6;
        let oy = 6;

        let sb_len = self.vt.scrollback.len();
        for r in 0..self.vt.rows {
            let py = oy + (r as i32) * (GLYPH_H as i32);
            let row_slice = if self.vt.scroll_offset > 0 {
                let virt = sb_len.saturating_sub(self.vt.scroll_offset) + r;
                if virt < sb_len {
                    &self.vt.scrollback[virt]
                } else {
                    let cr = virt - sb_len;
                    if cr < self.vt.rows {
                        &self.vt.cells[cr * self.vt.cols..(cr + 1) * self.vt.cols]
                    } else {
                        &[]
                    }
                }
            } else {
                &self.vt.cells[r * self.vt.cols..(r + 1) * self.vt.cols]
            };

            for (c, cell) in row_slice.iter().enumerate() {
                let px = ox + (c as i32) * (GLYPH_W as i32);
                let fg = ANSI_PALETTE[(cell.fg as usize) % 16];
                let bg = ANSI_PALETTE[(cell.bg as usize) % 16];
                let is_cur = focused
                    && self.vt.scroll_offset == 0
                    && r == self.vt.cursor_y
                    && c == self.vt.cursor_x;
                if is_cur {
                    pool.draw_char(px, py, cell.ch, Color::rgb(16, 20, 26), Some(ANSI_PALETTE[10]));
                } else {
                    let bg_opt = if cell.bg != 0 { Some(bg) } else { None };
                    if cell.ch != ' ' || bg_opt.is_some() {
                        pool.draw_char(px, py, cell.ch, fg, bg_opt);
                    }
                }
            }
        }
    }
}
