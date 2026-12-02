//! `vt(4)` Virtual Terminal emulator with ANSI/VT100 escape sequence parser,
//! 16-color SGR support, scrollback buffer, and direct `Framebuffer` rendering.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::fb::{Color, Framebuffer};
use crate::font::{GLYPH_H, GLYPH_W};

pub const ANSI_PALETTE: [Color; 16] = [
    Color::rgb(18, 22, 28),    // 0: Black
    Color::rgb(204, 62, 68),   // 1: Red
    Color::rgb(96, 184, 108),  // 2: Green
    Color::rgb(218, 178, 86),  // 3: Yellow
    Color::rgb(82, 146, 220),  // 4: Blue
    Color::rgb(176, 114, 214), // 5: Magenta
    Color::rgb(78, 186, 196),  // 6: Cyan
    Color::rgb(210, 216, 224), // 7: White
    Color::rgb(98, 108, 122),  // 8: Bright Black
    Color::rgb(240, 102, 108), // 9: Bright Red
    Color::rgb(130, 220, 142), // 10: Bright Green
    Color::rgb(246, 210, 120), // 11: Bright Yellow
    Color::rgb(122, 182, 248), // 12: Bright Blue
    Color::rgb(212, 152, 244), // 13: Bright Magenta
    Color::rgb(112, 220, 230), // 14: Bright Cyan
    Color::rgb(245, 248, 252), // 15: Bright White
];

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub ch: char,
    pub fg: u8,
    pub bg: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: 7,
            bg: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EscState {
    Normal,
    Esc,
    Csi,
}

pub struct VtConsole {
    pub id: usize,
    pub cols: usize,
    pub rows: usize,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub fg: u8,
    pub bg: u8,
    pub cells: Vec<Cell>,
    pub scrollback: Vec<Vec<Cell>>,
    pub scroll_offset: usize,
    pub cursor_visible: bool,
    esc_state: EscState,
    csi_buf: String,
    pub line_buf: String,
    pub dirty: bool,
}

impl VtConsole {
    pub fn new(id: usize, fb_width: u32, fb_height: u32) -> Self {
        let cols = (fb_width / GLYPH_W).max(40) as usize;
        let rows = (fb_height / GLYPH_H).max(15) as usize;
        Self {
            id,
            cols,
            rows,
            cursor_x: 0,
            cursor_y: 0,
            fg: 7,
            bg: 0,
            cells: vec![Cell::default(); cols * rows],
            scrollback: Vec::new(),
            scroll_offset: 0,
            cursor_visible: true,
            esc_state: EscState::Normal,
            csi_buf: String::new(),
            line_buf: String::new(),
            dirty: true,
        }
    }

    pub fn resize(&mut self, fb_width: u32, fb_height: u32) {
        let new_cols = (fb_width / GLYPH_W).max(40) as usize;
        let new_rows = (fb_height / GLYPH_H).max(15) as usize;
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }
        let mut new_cells = vec![Cell::default(); new_cols * new_rows];
        let copy_rows = self.rows.min(new_rows);
        let copy_cols = self.cols.min(new_cols);
        for r in 0..copy_rows {
            for c in 0..copy_cols {
                new_cells[r * new_cols + c] = self.cells[r * self.cols + c];
            }
        }
        self.cols = new_cols;
        self.rows = new_rows;
        self.cells = new_cells;
        self.cursor_x = self.cursor_x.min(new_cols - 1);
        self.cursor_y = self.cursor_y.min(new_rows - 1);
        self.dirty = true;
    }

    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            *cell = Cell {
                ch: ' ',
                fg: self.fg,
                bg: self.bg,
            };
        }
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.scroll_offset = 0;
        self.dirty = true;
    }

    pub fn write_str(&mut self, s: &str) {
        for ch in s.chars() {
            self.write_char(ch);
        }
        self.dirty = true;
    }

    pub fn write_char(&mut self, ch: char) {
        match self.esc_state {
            EscState::Normal => match ch {
                '\x1b' => {
                    self.esc_state = EscState::Esc;
                }
                '\n' => {
                    self.cursor_x = 0;
                    self.newline();
                }
                '\r' => {
                    self.cursor_x = 0;
                }
                '\x08' => {
                    if self.cursor_x > 0 {
                        self.cursor_x -= 1;
                    }
                }
                '\t' => {
                    let next_tab = ((self.cursor_x / 8) + 1) * 8;
                    self.cursor_x = next_tab.min(self.cols - 1);
                }
                c if !c.is_control() => {
                    if self.cursor_x >= self.cols {
                        self.cursor_x = 0;
                        self.newline();
                    }
                    let idx = self.cursor_y * self.cols + self.cursor_x;
                    if idx < self.cells.len() {
                        self.cells[idx] = Cell {
                            ch: c,
                            fg: self.fg,
                            bg: self.bg,
                        };
                    }
                    self.cursor_x += 1;
                }
                _ => {}
            },
            EscState::Esc => {
                if ch == '[' {
                    self.esc_state = EscState::Csi;
                    self.csi_buf.clear();
                } else {
                    self.esc_state = EscState::Normal;
                }
            }
            EscState::Csi => {
                if ch.is_ascii_digit() || ch == ';' || ch == '?' {
                    self.csi_buf.push(ch);
                } else {
                    self.exec_csi(ch);
                    self.esc_state = EscState::Normal;
                }
            }
        }
        self.dirty = true;
    }

    fn exec_csi(&mut self, final_ch: char) {
        let params: Vec<usize> = self
            .csi_buf
            .split(';')
            .map(|s| s.parse::<usize>().unwrap_or(0))
            .collect();
        let p0 = params.first().copied().unwrap_or(0);
        match final_ch {
            'm' => {
                if params.is_empty() || (params.len() == 1 && p0 == 0) {
                    self.fg = 7;
                    self.bg = 0;
                    return;
                }
                for &code in &params {
                    match code {
                        0 => {
                            self.fg = 7;
                            self.bg = 0;
                        }
                        1 => {
                            if self.fg < 8 {
                                self.fg += 8;
                            }
                        }
                        30..=37 => self.fg = (code - 30) as u8,
                        39 => self.fg = 7,
                        40..=47 => self.bg = (code - 40) as u8,
                        49 => self.bg = 0,
                        90..=97 => self.fg = (code - 90 + 8) as u8,
                        100..=107 => self.bg = (code - 100 + 8) as u8,
                        _ => {}
                    }
                }
            }
            'J' => {
                if p0 == 2 || p0 == 3 {
                    self.clear();
                } else if p0 == 0 {
                    let start = self.cursor_y * self.cols + self.cursor_x;
                    for c in &mut self.cells[start..] {
                        *c = Cell::default();
                    }
                }
            }
            'K' => {
                let row_start = self.cursor_y * self.cols;
                let row_end = row_start + self.cols;
                let from = if p0 == 2 {
                    row_start
                } else {
                    row_start + self.cursor_x.min(self.cols)
                };
                for c in &mut self.cells[from..row_end] {
                    *c = Cell::default();
                }
            }
            'H' | 'f' => {
                let r = params.first().copied().unwrap_or(1).max(1) - 1;
                let c = params.get(1).copied().unwrap_or(1).max(1) - 1;
                self.cursor_y = r.min(self.rows - 1);
                self.cursor_x = c.min(self.cols - 1);
            }
            'A' => {
                let n = p0.max(1);
                self.cursor_y = self.cursor_y.saturating_sub(n);
            }
            'B' => {
                let n = p0.max(1);
                self.cursor_y = (self.cursor_y + n).min(self.rows - 1);
            }
            'C' => {
                let n = p0.max(1);
                self.cursor_x = (self.cursor_x + n).min(self.cols - 1);
            }
            'D' => {
                let n = p0.max(1);
                self.cursor_x = self.cursor_x.saturating_sub(n);
            }
            _ => {}
        }
    }

    fn newline(&mut self) {
        if self.cursor_y + 1 < self.rows {
            self.cursor_y += 1;
        } else {
            // Push top line into scrollback
            let top = self.cells[..self.cols].to_vec();
            self.scrollback.push(top);
            if self.scrollback.len() > 500 {
                self.scrollback.remove(0);
            }
            let total = self.cells.len();
            self.cells.copy_within(self.cols..total, 0);
            let last_start = (self.rows - 1) * self.cols;
            for c in &mut self.cells[last_start..] {
                *c = Cell {
                    ch: ' ',
                    fg: self.fg,
                    bg: self.bg,
                };
            }
        }
    }

    pub fn scroll_up(&mut self, lines: usize) {
        self.scroll_offset = (self.scroll_offset + lines).min(self.scrollback.len());
        self.dirty = true;
    }

    pub fn scroll_down(&mut self, lines: usize) {
        self.scroll_offset = self.scroll_offset.saturating_sub(lines);
        self.dirty = true;
    }

    /// Renders this VT directly into the kernel `Framebuffer` at `(ox, oy)`.
    pub fn render_to_fb(&self, fb: &mut Framebuffer, ox: i32, oy: i32, show_cursor: bool) {
        fb.fill_rect(
            ox,
            oy,
            (self.cols as u32 * GLYPH_W) as i32,
            (self.rows as u32 * GLYPH_H) as i32,
            ANSI_PALETTE[0],
        );

        let sb_len = self.scrollback.len();
        for r in 0..self.rows {
            let py = oy + (r as i32) * (GLYPH_H as i32);
            let row_slice: &[Cell] = if self.scroll_offset > 0 {
                let virt_idx = sb_len.saturating_sub(self.scroll_offset) + r;
                if virt_idx < sb_len {
                    &self.scrollback[virt_idx]
                } else {
                    let cell_r = virt_idx - sb_len;
                    if cell_r < self.rows {
                        &self.cells[cell_r * self.cols..(cell_r + 1) * self.cols]
                    } else {
                        &[]
                    }
                }
            } else {
                &self.cells[r * self.cols..(r + 1) * self.cols]
            };

            for (c, cell) in row_slice.iter().enumerate() {
                if c >= self.cols {
                    break;
                }
                let px = ox + (c as i32) * (GLYPH_W as i32);
                let fg = ANSI_PALETTE[(cell.fg as usize) % 16];
                let bg = ANSI_PALETTE[(cell.bg as usize) % 16];
                let is_cursor = show_cursor
                    && self.cursor_visible
                    && self.scroll_offset == 0
                    && r == self.cursor_y
                    && c == self.cursor_x;
                if is_cursor {
                    fb.draw_char(px, py, cell.ch, ANSI_PALETTE[0], Some(ANSI_PALETTE[10]));
                } else {
                    let bg_opt = if cell.bg != 0 { Some(bg) } else { None };
                    if cell.ch != ' ' || bg_opt.is_some() {
                        fb.draw_char(px, py, cell.ch, fg, bg_opt);
                    }
                }
            }
        }
    }
}
