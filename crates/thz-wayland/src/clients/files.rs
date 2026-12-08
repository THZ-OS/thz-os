//! `thz-files`: Graphical BSD VFS file browser (`wl_shm`).

use alloc::format;
use alloc::string::String;
use thz_abi::{keycode, KeyEvent};
use thz_kernel::fb::Color;
use thz_kernel::{Kernel, NodeKind, Vfs};

use super::ClientAction;
use crate::protocol::WlShmPool;

pub struct FilesClient {
    pub cwd: String,
    pub selected: usize,
}

impl FilesClient {
    pub fn new() -> Self {
        Self {
            cwd: "/home/root".into(),
            selected: 0,
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent, kernel: &mut Kernel) -> ClientAction {
        if !ev.pressed {
            return ClientAction::None;
        }
        let entries = kernel.vfs.readdir(&self.cwd).unwrap_or_default();
        match ev.keycode {
            keycode::UP => {
                self.selected = self.selected.saturating_sub(1);
                ClientAction::None
            }
            keycode::DOWN => {
                if !entries.is_empty() {
                    self.selected = (self.selected + 1).min(entries.len() - 1);
                }
                ClientAction::None
            }
            keycode::BACKSPACE => {
                self.cwd = Vfs::normalize_path(&self.cwd, "..");
                self.selected = 0;
                ClientAction::None
            }
            keycode::ENTER => self.activate_entry(&entries, kernel),
            _ => ClientAction::None,
        }
    }

    pub fn handle_click(&mut self, lx: i32, ly: i32, kernel: &mut Kernel) -> ClientAction {
        // Toolbar at y: 0..34
        if ly < 34 {
            if (8..68).contains(&lx) {
                self.cwd = Vfs::normalize_path(&self.cwd, "..");
                self.selected = 0;
            } else if (76..144).contains(&lx) {
                self.cwd = "/home/root".into();
                self.selected = 0;
            } else if (152..210).contains(&lx) {
                self.cwd = "/".into();
                self.selected = 0;
            }
            return ClientAction::None;
        }

        let row_idx = ((ly - 42) / 22) as usize;
        let entries = kernel.vfs.readdir(&self.cwd).unwrap_or_default();
        if row_idx < entries.len() {
            if self.selected == row_idx {
                return self.activate_entry(&entries, kernel);
            } else {
                self.selected = row_idx;
            }
        }
        ClientAction::None
    }

    fn activate_entry(&mut self, entries: &[thz_kernel::DirEntry], _kernel: &Kernel) -> ClientAction {
        if let Some(e) = entries.get(self.selected) {
            let child = if self.cwd == "/" {
                format!("/{}", e.name)
            } else {
                format!("{}/{}", self.cwd, e.name)
            };
            if e.kind == NodeKind::Directory {
                self.cwd = child;
                self.selected = 0;
                return ClientAction::None;
            } else if e.kind == NodeKind::File {
                return ClientAction::OpenFileInEditor(child);
            }
        }
        ClientAction::None
    }

    pub fn render(&self, pool: &mut WlShmPool, kernel: &Kernel) {
        pool.fill(Color::rgb(24, 29, 38));
        // Toolbar
        pool.fill_rect(0, 0, pool.width as i32, 34, Color::rgb(34, 41, 54));
        pool.fill_rect(8, 6, 60, 22, Color::rgb(54, 66, 86));
        pool.draw_text(18, 9, "[Up]", Color::rgb(230, 236, 244), None);

        pool.fill_rect(76, 6, 68, 22, Color::rgb(54, 66, 86));
        pool.draw_text(84, 9, "[Home]", Color::rgb(230, 236, 244), None);

        pool.fill_rect(152, 6, 56, 22, Color::rgb(54, 66, 86));
        pool.draw_text(162, 9, "[ / ]", Color::rgb(230, 236, 244), None);

        pool.draw_text(220, 9, &self.cwd, Color::rgb(122, 182, 248), None);

        let entries = kernel.vfs.readdir(&self.cwd).unwrap_or_default();
        let mut y = 42;
        for (idx, e) in entries.iter().enumerate() {
            if y + 20 > pool.height as i32 {
                break;
            }
            if idx == self.selected {
                pool.fill_rect(4, y - 2, pool.width as i32 - 8, 20, Color::rgb(52, 82, 128));
            }
            let (tag, col) = match e.kind {
                NodeKind::Directory => ("[DIR]", Color::rgb(122, 182, 248)),
                NodeKind::Symlink => ("[LNK]", Color::rgb(112, 220, 230)),
                NodeKind::CharDev => ("[DEV]", Color::rgb(246, 210, 120)),
                NodeKind::File => ("[FIL]", Color::rgb(210, 216, 224)),
            };
            pool.draw_text(12, y, tag, col, None);
            pool.draw_text(62, y, &e.name, Color::rgb(236, 240, 246), None);
            let sz = format!("{} B", e.size);
            pool.draw_text(pool.width as i32 - 84, y, &sz, Color::rgb(150, 162, 180), None);
            y += 22;
        }

        pool.fill_rect(0, pool.height as i32 - 22, pool.width as i32, 22, Color::rgb(30, 36, 46));
        pool.draw_text(
            10,
            pool.height as i32 - 19,
            "Click to select, double-click/Enter to open dir or edit file",
            Color::rgb(150, 162, 180),
            None,
        );
    }
}
