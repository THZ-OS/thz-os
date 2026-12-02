//! Software Wayland Compositor & Window Manager (`thz-wayland`).

use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;
use thz_abi::{keycode, mouse_btn, KeyEvent, MouseEvent, Syscall};
use thz_kernel::fb::Color;
use thz_kernel::Kernel;

use crate::clients::editor::EditorClient;
use crate::clients::files::FilesClient;
use crate::clients::shm_demo::ShmDemoClient;
use crate::clients::sysmon::SysmonClient;
use crate::clients::terminal::TerminalClient;
use crate::clients::{ClientAction, WaylandClient};
use crate::protocol::{ObjectId, WlDisplay, WlRegistry, WlSeat, WlSurface, XdgToplevel};

pub const PANEL_H: i32 = 30;
pub const TITLEBAR_H: i32 = 28;

pub struct ManagedWindow {
    pub pid: u32,
    pub surface: WlSurface,
    pub toplevel: XdgToplevel,
    pub client: WaylandClient,
}

#[derive(Clone, Copy, Debug)]
enum DragMode {
    None,
    Move { win_id: ObjectId, off_x: i32, off_y: i32 },
    Resize { win_id: ObjectId, start_x: i32, start_y: i32, orig_w: u32, orig_h: u32 },
}

pub struct WaylandCompositor {
    pub display: WlDisplay,
    pub registry: WlRegistry,
    pub seat: WlSeat,
    pub windows: Vec<ManagedWindow>,
    pub active_workspace: usize,
    pub launcher_open: bool,
    pub next_obj_id: ObjectId,
    drag_mode: DragMode,
    prev_buttons: u32,
    pub pending_action: Option<ClientAction>,
}

impl WaylandCompositor {
    pub fn new(kernel: &mut Kernel) -> Self {
        let mut comp = Self {
            display: WlDisplay { id: 1 },
            registry: WlRegistry::default(),
            seat: WlSeat {
                id: 4,
                pointer_x: (kernel.fb.width / 2) as i32,
                pointer_y: (kernel.fb.height / 2) as i32,
                ..Default::default()
            },
            windows: Vec::new(),
            active_workspace: 0,
            launcher_open: false,
            next_obj_id: 10,
            drag_mode: DragMode::None,
            prev_buttons: 0,
            pending_action: None,
        };
        // Launch default desktop apps: Terminal + System Monitor
        comp.spawn_terminal(kernel, 44, 62, 680, 460);
        comp.spawn_sysmon(kernel, 756, 62, 470, 460);
        comp.focus_window_idx(0);
        comp
    }

    fn alloc_id(&mut self) -> ObjectId {
        let id = self.next_obj_id;
        self.next_obj_id += 1;
        id
    }

    pub fn spawn_terminal(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let term = TerminalClient::new(w, h);
        self.add_window(kernel, x, y, w, h, WaylandClient::Terminal(term));
    }

    pub fn spawn_files(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let files = FilesClient::new();
        self.add_window(kernel, x, y, w, h, WaylandClient::Files(files));
    }

    pub fn spawn_editor(&mut self, kernel: &mut Kernel, path: &str, x: i32, y: i32, w: u32, h: u32) {
        let ed = EditorClient::open(path, kernel);
        self.add_window(kernel, x, y, w, h, WaylandClient::Editor(ed));
    }

    pub fn spawn_sysmon(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let mon = SysmonClient::new();
        self.add_window(kernel, x, y, w, h, WaylandClient::Sysmon(mon));
    }

    pub fn spawn_shm_demo(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let demo = ShmDemoClient::new();
        self.add_window(kernel, x, y, w, h, WaylandClient::ShmDemo(demo));
    }

    fn add_window(
        &mut self,
        kernel: &mut Kernel,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        client: WaylandClient,
    ) {
        kernel.record_syscall(Syscall::WaylandConnect);
        let surf_id = self.alloc_id();
        let top_id = self.alloc_id();
        let app_id = client.app_id().to_string();
        let title = client.title();
        let pid = kernel.procs.spawn(1, "ttyv3", &format!("/usr/local/bin/{}", app_id), 1024);

        let surface = WlSurface::new(surf_id, x, y, w, h);
        let toplevel = XdgToplevel {
            id: top_id,
            surface_id: surf_id,
            title,
            app_id,
            workspace: self.active_workspace,
            maximized: false,
            minimized: false,
            focused: true,
            close_requested: false,
            saved_rect: None,
        };
        for win in &mut self.windows {
            win.toplevel.focused = false;
        }
        self.windows.push(ManagedWindow {
            pid,
            surface,
            toplevel,
            client,
        });
        self.seat.keyboard_focus = Some(surf_id);
        kernel.wayland_clients = self.windows.len() as u32;
    }

    fn focus_window_idx(&mut self, idx: usize) {
        if idx >= self.windows.len() {
            return;
        }
        let win = self.windows.remove(idx);
        for w in &mut self.windows {
            w.toplevel.focused = false;
        }
        let mut win = win;
        win.toplevel.focused = true;
        win.toplevel.minimized = false;
        self.seat.keyboard_focus = Some(win.surface.id);
        self.windows.push(win);
    }

    pub fn handle_key(&mut self, ev: KeyEvent, kernel: &mut Kernel) {
        if !ev.pressed {
            return;
        }
        // Alt+1..4 switches workspace
        if ev.has_alt() {
            match ev.ch {
                Some('1') => {
                    self.active_workspace = 0;
                    return;
                }
                Some('2') => {
                    self.active_workspace = 1;
                    return;
                }
                Some('3') => {
                    self.active_workspace = 2;
                    return;
                }
                Some('4') => {
                    self.active_workspace = 3;
                    return;
                }
                _ => {}
            }
            if ev.keycode == keycode::ENTER {
                let offset = (self.windows.len() as i32) * 24;
                self.spawn_terminal(kernel, 80 + offset, 80 + offset, 640, 420);
                return;
            }
        }

        // Route to focused window on active workspace
        if let Some(idx) = self
            .windows
            .iter()
            .rposition(|w| w.toplevel.workspace == self.active_workspace && w.toplevel.focused && !w.toplevel.minimized)
        {
            let act = self.windows[idx].client.handle_key(ev, kernel);
            self.windows[idx].toplevel.title = self.windows[idx].client.title();
            self.process_client_action(act, kernel);
        }
    }

    pub fn paste_text(&mut self, text: &str, kernel: &mut Kernel) {
        if let Some(idx) = self
            .windows
            .iter()
            .rposition(|w| w.toplevel.workspace == self.active_workspace && w.toplevel.focused)
        {
            self.windows[idx].client.paste_text(text, kernel);
            self.windows[idx].toplevel.title = self.windows[idx].client.title();
        }
    }

    pub fn handle_mouse(&mut self, ev: MouseEvent, kernel: &mut Kernel) {
        self.seat.pointer_x = ev.x.clamp(0, kernel.fb.width as i32 - 1);
        self.seat.pointer_y = ev.y.clamp(0, kernel.fb.height as i32 - 1);
        let left_down = (ev.buttons & mouse_btn::LEFT) != 0;
        let left_just_pressed = left_down && (self.prev_buttons & mouse_btn::LEFT) == 0;
        let left_just_released = !left_down && (self.prev_buttons & mouse_btn::LEFT) != 0;
        self.prev_buttons = ev.buttons;
        self.seat.buttons = ev.buttons;

        // Handle active drag/resize
        if left_just_released {
            self.drag_mode = DragMode::None;
        }
        match self.drag_mode {
            DragMode::Move { win_id, off_x, off_y } if left_down => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.surface.id == win_id) {
                    w.surface.x = self.seat.pointer_x - off_x;
                    w.surface.y = (self.seat.pointer_y - off_y).max(PANEL_H);
                }
                return;
            }
            DragMode::Resize {
                win_id,
                start_x,
                start_y,
                orig_w,
                orig_h,
            } if left_down => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.surface.id == win_id) {
                    let nw = (orig_w as i32 + (self.seat.pointer_x - start_x)).max(240) as u32;
                    let nh = (orig_h as i32 + (self.seat.pointer_y - start_y)).max(160) as u32;
                    w.surface.width = nw;
                    w.surface.height = nh;
                    w.surface.committed_pool.resize(nw, nh);
                }
                return;
            }
            _ => {}
        }

        // Scroll wheel over hovered window
        if ev.wheel_y != 0 {
            if let Some(idx) = self.hit_test_window(self.seat.pointer_x, self.seat.pointer_y) {
                let lx = self.seat.pointer_x - self.windows[idx].surface.x;
                let ly = self.seat.pointer_y - (self.windows[idx].surface.y + TITLEBAR_H);
                let act = self.windows[idx].client.handle_click(lx, ly, ev.wheel_y, kernel);
                self.process_client_action(act, kernel);
            }
            return;
        }

        if !left_just_pressed {
            return;
        }

        // Panel bar clicks
        if self.seat.pointer_y < PANEL_H {
            if self.seat.pointer_x < 104 {
                self.launcher_open = !self.launcher_open;
                return;
            }
            // Workspace buttons at x: 112..240 (30px each)
            if (112..232).contains(&self.seat.pointer_x) {
                let ws = ((self.seat.pointer_x - 112) / 30) as usize;
                if ws < 4 {
                    self.active_workspace = ws;
                    self.launcher_open = false;
                }
                return;
            }
            // VT1..VT4 quick switch on panel right (optional)
            self.launcher_open = false;
            return;
        }

        // Launcher dropdown clicks
        if self.launcher_open {
            if (6..230).contains(&self.seat.pointer_x) && (PANEL_H..PANEL_H + 7 * 28).contains(&self.seat.pointer_y) {
                let item = (self.seat.pointer_y - PANEL_H) / 28;
                self.launcher_open = false;
                let off = (self.windows.len() as i32 % 5) * 28;
                match item {
                    0 => self.spawn_terminal(kernel, 70 + off, 70 + off, 660, 440),
                    1 => self.spawn_files(kernel, 110 + off, 85 + off, 560, 400),
                    2 => self.spawn_editor(kernel, "/home/root/README.txt", 140 + off, 95 + off, 620, 420),
                    3 => self.spawn_sysmon(kernel, 180 + off, 105 + off, 480, 440),
                    4 => self.spawn_shm_demo(kernel, 220 + off, 120 + off, 420, 320),
                    5 => self.pending_action = Some(ClientAction::SwitchVt(0)),
                    6 => self.pending_action = Some(ClientAction::Reboot),
                    _ => {}
                }
                return;
            }
            self.launcher_open = false;
        }

        // Window hit-test (top-most first)
        if let Some(idx) = self.hit_test_window(self.seat.pointer_x, self.seat.pointer_y) {
            self.focus_window_idx(idx);
            let last_idx = self.windows.len() - 1;
            let sx = self.windows[last_idx].surface.x;
            let sy = self.windows[last_idx].surface.y;
            let sw = self.windows[last_idx].surface.width as i32;
            let sh = self.windows[last_idx].surface.height as i32;
            let win_id = self.windows[last_idx].surface.id;

            // Titlebar interactions
            if self.seat.pointer_y >= sy && self.seat.pointer_y < sy + TITLEBAR_H {
                // Close button [X] on right
                if self.seat.pointer_x >= sx + sw - 26 {
                    let removed = self.windows.remove(last_idx);
                    kernel.procs.kill_by_command(&removed.toplevel.app_id);
                    kernel.wayland_clients = self.windows.len() as u32;
                    return;
                }
                // Maximize button [+]
                if self.seat.pointer_x >= sx + sw - 52 {
                    let w = &mut self.windows[last_idx];
                    if w.toplevel.maximized {
                        if let Some((ox, oy, ow, oh)) = w.toplevel.saved_rect.take() {
                            w.surface.x = ox;
                            w.surface.y = oy;
                            w.surface.width = ow;
                            w.surface.height = oh;
                            w.surface.committed_pool.resize(ow, oh);
                        }
                        w.toplevel.maximized = false;
                    } else {
                        w.toplevel.saved_rect = Some((w.surface.x, w.surface.y, w.surface.width, w.surface.height));
                        w.surface.x = 0;
                        w.surface.y = PANEL_H;
                        w.surface.width = kernel.fb.width;
                        w.surface.height = (kernel.fb.height as i32 - PANEL_H - TITLEBAR_H).max(160) as u32;
                        w.surface.committed_pool.resize(w.surface.width, w.surface.height);
                        w.toplevel.maximized = true;
                    }
                    return;
                }
                // Drag-move
                self.drag_mode = DragMode::Move {
                    win_id,
                    off_x: self.seat.pointer_x - sx,
                    off_y: self.seat.pointer_y - sy,
                };
                return;
            }

            // Bottom-right resize grip (16x16)
            let body_bottom = sy + TITLEBAR_H + sh;
            if self.seat.pointer_x >= sx + sw - 16 && self.seat.pointer_y >= body_bottom - 16 {
                self.drag_mode = DragMode::Resize {
                    win_id,
                    start_x: self.seat.pointer_x,
                    start_y: self.seat.pointer_y,
                    orig_w: sw as u32,
                    orig_h: sh as u32,
                };
                return;
            }

            // Forward click to client surface
            let lx = self.seat.pointer_x - sx;
            let ly = self.seat.pointer_y - (sy + TITLEBAR_H);
            let act = self.windows[last_idx].client.handle_click(lx, ly, 0, kernel);
            self.windows[last_idx].toplevel.title = self.windows[last_idx].client.title();
            self.process_client_action(act, kernel);
        }
    }

    fn hit_test_window(&self, px: i32, py: i32) -> Option<usize> {
        for (idx, w) in self.windows.iter().enumerate().rev() {
            if w.toplevel.workspace != self.active_workspace || w.toplevel.minimized {
                continue;
            }
            let x0 = w.surface.x;
            let y0 = w.surface.y;
            let x1 = x0 + w.surface.width as i32;
            let y1 = y0 + TITLEBAR_H + w.surface.height as i32;
            if px >= x0 && px < x1 && py >= y0 && py < y1 {
                return Some(idx);
            }
        }
        None
    }

    fn process_client_action(&mut self, act: ClientAction, kernel: &mut Kernel) {
        match act {
            ClientAction::None => {}
            ClientAction::OpenFileInEditor(path) => {
                let off = (self.windows.len() as i32 % 5) * 24;
                self.spawn_editor(kernel, &path, 150 + off, 95 + off, 620, 420);
            }
            other => {
                self.pending_action = Some(other);
            }
        }
    }

    pub fn render(&mut self, kernel: &mut Kernel, now_ms: f64) {
        // Desktop wallpaper (clean BSD dark slate gradient)
        let w = kernel.fb.width as i32;
        let h = kernel.fb.height as i32;
        kernel.fb.fill_rect(0, 0, w, h, Color::rgb(18, 25, 38));
        kernel.fb.fill_rect(0, h / 2, w, h - h / 2, Color::rgb(14, 20, 31));
        kernel.fb.draw_text(
            w - 230,
            h - 26,
            "THZ-BSD 1.0 • Wayland wl_shm",
            Color::rgb(68, 86, 114),
            None,
        );

        // Render & composite windows on active workspace
        for win in &mut self.windows {
            if win.toplevel.workspace != self.active_workspace || win.toplevel.minimized {
                continue;
            }
            // Client renders into its own wl_shm_pool buffer
            win.client.render(
                &mut win.surface.committed_pool,
                kernel,
                now_ms,
                win.toplevel.focused,
            );
            win.toplevel.title = win.client.title();

            let sx = win.surface.x;
            let sy = win.surface.y;
            let sw = win.surface.width as i32;
            let sh = win.surface.height as i32;

            // Drop shadow
            kernel
                .fb
                .fill_rect(sx + 6, sy + 6, sw, TITLEBAR_H + sh, Color::rgba(0, 0, 0, 96));

            // Server-side titlebar
            let tb_col = if win.toplevel.focused {
                Color::rgb(38, 52, 74)
            } else {
                Color::rgb(28, 35, 48)
            };
            kernel.fb.fill_rect(sx, sy, sw, TITLEBAR_H, tb_col);
            kernel
                .fb
                .draw_text(sx + 10, sy + 6, &win.toplevel.title, Color::rgb(235, 240, 248), None);

            // Maximize [+] & Close [X] buttons
            kernel.fb.fill_rect(sx + sw - 50, sy + 5, 20, 18, Color::rgb(54, 72, 98));
            kernel.fb.draw_text(sx + sw - 44, sy + 6, "+", Color::rgb(230, 236, 244), None);

            kernel.fb.fill_rect(sx + sw - 25, sy + 5, 20, 18, Color::rgb(176, 58, 64));
            kernel.fb.draw_text(sx + sw - 19, sy + 6, "x", Color::rgb(250, 240, 240), None);

            // Blit client's wl_shm buffer
            kernel.fb.blit_rgba(
                sx,
                sy + TITLEBAR_H,
                &win.surface.committed_pool.data,
                win.surface.committed_pool.width,
                win.surface.committed_pool.height,
            );

            // Outer border + resize grip
            let border = if win.toplevel.focused {
                Color::rgb(82, 138, 210)
            } else {
                Color::rgb(48, 58, 76)
            };
            kernel.fb.stroke_rect(sx, sy, sw, TITLEBAR_H + sh, 1, border);
            kernel
                .fb
                .fill_rect(sx + sw - 8, sy + TITLEBAR_H + sh - 8, 6, 6, Color::rgb(110, 130, 160));
        }

        // Top BSD Panel
        kernel.fb.fill_rect(0, 0, w, PANEL_H, Color::rgb(24, 30, 42));
        kernel.fb.fill_rect(0, PANEL_H - 1, w, 1, Color::rgb(52, 66, 90));

        // Launcher button
        kernel.fb.fill_rect(6, 4, 96, 22, Color::rgb(168, 48, 56));
        kernel.fb.draw_text(14, 7, "THZ-BSD", Color::rgb(252, 244, 244), None);

        // Workspaces 1..4
        for ws in 0..4 {
            let bx = 112 + (ws as i32) * 30;
            let bg = if ws == self.active_workspace {
                Color::rgb(64, 112, 176)
            } else {
                Color::rgb(36, 44, 58)
            };
            kernel.fb.fill_rect(bx, 4, 26, 22, bg);
            kernel.fb.draw_text(bx + 9, 7, &format!("{}", ws + 1), Color::rgb(235, 240, 248), None);
        }

        // Right-side sysctl telemetry
        let used_kb = kernel.sysctl.get("vm.stats.used_kb").unwrap_or("0");
        let stats = format!(
            "procs:{} | mem:{}K | up:{}s | ttyv3",
            kernel.procs.count(),
            used_kb,
            kernel.uptime_secs()
        );
        kernel
            .fb
            .draw_text(w - (stats.len() as i32 * 8) - 12, 7, &stats, Color::rgb(176, 192, 214), None);

        // Launcher dropdown
        if self.launcher_open {
            let items = [
                "Terminal (thz-term)",
                "File Manager (thz-files)",
                "Text Editor (thz-edit)",
                "System Monitor (thz-sysmon)",
                "wl_shm Plasma (thz-shm-demo)",
                "Switch to ttyv0 (VT1)",
                "Reboot System",
            ];
            let mh = (items.len() as i32) * 28 + 4;
            kernel.fb.fill_rect(6, PANEL_H, 232, mh, Color::rgb(26, 33, 46));
            kernel.fb.stroke_rect(6, PANEL_H, 232, mh, 1, Color::rgb(78, 98, 128));
            for (i, label) in items.iter().enumerate() {
                kernel.fb.draw_text(
                    16,
                    PANEL_H + 6 + (i as i32) * 28,
                    label,
                    Color::rgb(230, 236, 244),
                    None,
                );
            }
        }

        // Software mouse cursor
        let cx = self.seat.pointer_x;
        let cy = self.seat.pointer_y;
        for row in 0..12 {
            let span = (12 - row).min(8);
            kernel.fb.fill_rect(cx, cy + row, span, 1, Color::rgb(255, 255, 255));
            kernel.fb.put_pixel(cx, cy + row, Color::rgb(12, 16, 22));
            kernel.fb.put_pixel(cx + span - 1, cy + row, Color::rgb(12, 16, 22));
        }
    }
}
