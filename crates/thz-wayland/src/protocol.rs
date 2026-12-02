//! Wayland protocol object model (`wl_display`, `wl_registry`, `wl_compositor`,
//! `wl_shm`, `wl_shm_pool`, `wl_buffer`, `wl_surface`, `xdg_toplevel`, `wl_seat`).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use thz_kernel::fb::Color;
use thz_kernel::font::{self, GLYPH_H, GLYPH_W};

pub type ObjectId = u32;

#[derive(Clone, Debug)]
pub struct WlDisplay {
    pub id: ObjectId,
}

#[derive(Clone, Debug)]
pub struct WlRegistry {
    pub id: ObjectId,
    pub globals: Vec<(&'static str, u32)>,
}

impl Default for WlRegistry {
    fn default() -> Self {
        Self {
            id: 2,
            globals: vec![
                ("wl_compositor", 5),
                ("wl_shm", 1),
                ("xdg_wm_base", 3),
                ("wl_seat", 7),
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct WlCompositor {
    pub id: ObjectId,
}

#[derive(Clone, Debug)]
pub struct WlShm {
    pub id: ObjectId,
}

/// Shared-memory pixel pool (`wl_shm_pool`) owned by a Wayland client.
#[derive(Clone, Debug)]
pub struct WlShmPool {
    pub id: ObjectId,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl WlShmPool {
    pub fn new(id: ObjectId, width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        Self {
            id,
            width,
            height,
            data: vec![0; len],
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(120);
        let h = height.max(80);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.data.resize((w as usize) * (h as usize) * 4, 0);
    }

    pub fn fill(&mut self, c: Color) {
        for px in self.data.chunks_exact_mut(4) {
            px[0] = c.0;
            px[1] = c.1;
            px[2] = c.2;
            px[3] = c.3;
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let stride = self.width as usize * 4;
        for py in y0..y1 {
            let start = (py as usize) * stride + (x0 as usize) * 4;
            let end = (py as usize) * stride + (x1 as usize) * 4;
            for px in self.data[start..end].chunks_exact_mut(4) {
                px[0] = c.0;
                px[1] = c.1;
                px[2] = c.2;
                px[3] = c.3;
            }
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    #[inline]
    pub fn put_pixel(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        self.data[idx] = c.0;
        self.data[idx + 1] = c.1;
        self.data[idx + 2] = c.2;
        self.data[idx + 3] = c.3;
    }

    pub fn draw_char(&mut self, x: i32, y: i32, ch: char, fg: Color, bg: Option<Color>) {
        let bits = font::glyph(ch);
        if let Some(bgc) = bg {
            self.fill_rect(x, y, GLYPH_W as i32, GLYPH_H as i32, bgc);
        }
        for (row, &byte) in bits.iter().enumerate() {
            if byte == 0 {
                continue;
            }
            let py = y + row as i32;
            if py < 0 || py >= self.height as i32 {
                continue;
            }
            for col in 0..8 {
                if (byte & (0x80 >> col)) != 0 {
                    self.put_pixel(x + col, py, fg);
                }
            }
        }
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, fg: Color, bg: Option<Color>) {
        let mut cx = x;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            if cx + GLYPH_W as i32 > self.width as i32 {
                break;
            }
            self.draw_char(cx, y, ch, fg, bg);
            cx += GLYPH_W as i32;
        }
    }
}

#[derive(Clone, Debug)]
pub struct WlBuffer {
    pub id: ObjectId,
    pub pool_id: ObjectId,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug)]
pub struct DamageRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug)]
pub struct WlSurface {
    pub id: ObjectId,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub committed_pool: WlShmPool,
    pub damage: Vec<DamageRect>,
    pub committed: bool,
}

impl WlSurface {
    pub fn new(id: ObjectId, x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            id,
            x,
            y,
            width,
            height,
            committed_pool: WlShmPool::new(id + 1000, width, height),
            damage: Vec::new(),
            committed: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct XdgToplevel {
    pub id: ObjectId,
    pub surface_id: ObjectId,
    pub title: String,
    pub app_id: String,
    pub workspace: usize,
    pub maximized: bool,
    pub minimized: bool,
    pub focused: bool,
    pub close_requested: bool,
    pub saved_rect: Option<(i32, i32, u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct WlSeat {
    pub id: ObjectId,
    pub pointer_focus: Option<ObjectId>,
    pub keyboard_focus: Option<ObjectId>,
    pub pointer_x: i32,
    pub pointer_y: i32,
    pub buttons: u32,
}
