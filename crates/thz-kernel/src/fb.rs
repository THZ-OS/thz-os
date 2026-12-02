//! RGBA32 software framebuffer (`/dev/fb0`) and 2D drawing primitives.

use alloc::vec;
use alloc::vec::Vec;

use crate::font::{self, GLYPH_H, GLYPH_W};

/// RGBA8888 color packed as `[r, g, b, a]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b, 255)
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(r, g, b, a)
    }
}

/// Software RGBA32 framebuffer owned by the kernel.
pub struct Framebuffer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub dirty: bool,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(320);
        let h = height.max(240);
        let len = (w as usize) * (h as usize) * 4;
        Self {
            width: w,
            height: h,
            data: vec![0; len],
            dirty: true,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(320);
        let h = height.max(240);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.data.resize((w as usize) * (h as usize) * 4, 0);
        self.dirty = true;
    }

    pub fn clear(&mut self, c: Color) {
        for px in self.data.chunks_exact_mut(4) {
            px[0] = c.0;
            px[1] = c.1;
            px[2] = c.2;
            px[3] = c.3;
        }
        self.dirty = true;
    }

    #[inline]
    pub fn put_pixel(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        if c.3 == 255 {
            self.data[idx] = c.0;
            self.data[idx + 1] = c.1;
            self.data[idx + 2] = c.2;
            self.data[idx + 3] = 255;
        } else if c.3 > 0 {
            let a = c.3 as u32;
            let inv = 255 - a;
            self.data[idx] = ((c.0 as u32 * a + self.data[idx] as u32 * inv) / 255) as u8;
            self.data[idx + 1] = ((c.1 as u32 * a + self.data[idx + 1] as u32 * inv) / 255) as u8;
            self.data[idx + 2] = ((c.2 as u32 * a + self.data[idx + 2] as u32 * inv) / 255) as u8;
            self.data[idx + 3] = 255;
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
        if c.3 == 255 {
            for py in y0..y1 {
                let row_start = (py as usize) * stride + (x0 as usize) * 4;
                let row_end = (py as usize) * stride + (x1 as usize) * 4;
                for px in self.data[row_start..row_end].chunks_exact_mut(4) {
                    px[0] = c.0;
                    px[1] = c.1;
                    px[2] = c.2;
                    px[3] = 255;
                }
            }
        } else if c.3 > 0 {
            let a = c.3 as u32;
            let inv = 255 - a;
            for py in y0..y1 {
                let row_start = (py as usize) * stride + (x0 as usize) * 4;
                let row_end = (py as usize) * stride + (x1 as usize) * 4;
                for px in self.data[row_start..row_end].chunks_exact_mut(4) {
                    px[0] = ((c.0 as u32 * a + px[0] as u32 * inv) / 255) as u8;
                    px[1] = ((c.1 as u32 * a + px[1] as u32 * inv) / 255) as u8;
                    px[2] = ((c.2 as u32 * a + px[2] as u32 * inv) / 255) as u8;
                    px[3] = 255;
                }
            }
        }
        self.dirty = true;
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, thickness: i32, c: Color) {
        if w <= 0 || h <= 0 || thickness <= 0 {
            return;
        }
        self.fill_rect(x, y, w, thickness, c);
        self.fill_rect(x, y + h - thickness, w, thickness, c);
        self.fill_rect(x, y, thickness, h, c);
        self.fill_rect(x + w - thickness, y, thickness, h, c);
    }

    /// Blits an external RGBA32 buffer (e.g. a Wayland `wl_shm` surface) onto the framebuffer.
    pub fn blit_rgba(&mut self, dst_x: i32, dst_y: i32, src: &[u8], src_w: u32, src_h: u32) {
        if src_w == 0 || src_h == 0 {
            return;
        }
        let x0 = dst_x.max(0);
        let y0 = dst_y.max(0);
        let x1 = (dst_x + src_w as i32).min(self.width as i32);
        let y1 = (dst_y + src_h as i32).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let dst_stride = self.width as usize * 4;
        let src_stride = src_w as usize * 4;
        let copy_cols = (x1 - x0) as usize;
        let src_x_off = (x0 - dst_x) as usize * 4;

        for py in y0..y1 {
            let sy = (py - dst_y) as usize;
            let src_row_start = sy * src_stride + src_x_off;
            let src_row_end = src_row_start + copy_cols * 4;
            if src_row_end > src.len() {
                break;
            }
            let dst_row_start = (py as usize) * dst_stride + (x0 as usize) * 4;
            let dst_row_end = dst_row_start + copy_cols * 4;
            self.data[dst_row_start..dst_row_end]
                .copy_from_slice(&src[src_row_start..src_row_end]);
        }
        self.dirty = true;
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
        self.dirty = true;
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, fg: Color, bg: Option<Color>) {
        let mut cx = x;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            self.draw_char(cx, y, ch, fg, bg);
            cx += GLYPH_W as i32;
        }
    }
}
