//! `thz-shm-demo`: 60 FPS animated `wl_shm` pixel shader demo (like `weston-simple-shm`).

use thz_kernel::fb::Color;

use crate::protocol::WlShmPool;

pub struct ShmDemoClient {
    pub frame: u32,
}

impl ShmDemoClient {
    pub fn new() -> Self {
        Self { frame: 0 }
    }

    pub fn render(&mut self, pool: &mut WlShmPool, now_ms: f64) {
        self.frame = self.frame.wrapping_add(1);
        let t = (now_ms * 0.0025) as f32;
        let w = pool.width as usize;
        let h = pool.height as usize;

        for y in 0..h {
            let fy = (y as f32) * 0.035;
            for x in 0..w {
                let fx = (x as f32) * 0.035;
                let v = (fx + t).sin() + (fy - t * 0.8).cos() + ((fx + fy + t) * 0.6).sin();
                let norm = (v + 3.0) / 6.0;
                let r = (norm * 180.0 + 40.0).clamp(0.0, 255.0) as u8;
                let g = ((1.0 - norm) * 140.0 + 50.0).clamp(0.0, 255.0) as u8;
                let b = (((norm * 6.28).sin() * 0.5 + 0.5) * 220.0 + 35.0).clamp(0.0, 255.0) as u8;
                let idx = (y * w + x) * 4;
                pool.data[idx] = r;
                pool.data[idx + 1] = g;
                pool.data[idx + 2] = b;
                pool.data[idx + 3] = 255;
            }
        }

        pool.fill_rect(10, 10, 270, 24, Color::rgba(14, 18, 26, 220));
        pool.draw_text(
            18,
            14,
            &format!("wl_shm 60fps | frame #{}", self.frame),
            Color::rgb(240, 246, 252),
            None,
        );
    }
}
