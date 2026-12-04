//! Software Wayland Compositor & Window Manager (`thz-wayland`).

use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;
use thz_abi::{keycode, mouse_btn, KeyEvent, MouseEvent, Syscall};
use thz_kernel::fb::Color;
use thz_kernel::Kernel;

use crate::clients::bench::BenchClient;
use crate::clients::editor::EditorClient;
use crate::clients::escpos::EscPosClient;
use crate::clients::files::FilesClient;
use crate::clients::re::ReClient;
use crate::clients::sysmon::SysmonClient;
use crate::clients::terminal::TerminalClient;
use crate::clients::{ClientAction, WaylandClient};
use crate::protocol::{ObjectId, WlDisplay, WlRegistry, WlSeat, WlSurface, XdgToplevel};

pub const PANEL_H: i32 = 30;
pub const TITLEBAR_H: i32 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WmProfile {
    Desktop,
    Floating,
    Tiling,
    Compact,
}

impl WmProfile {
    pub fn name(self) -> &'static str {
        match self {
            WmProfile::Desktop => "Desktop",
            WmProfile::Floating => "Floating",
            WmProfile::Tiling => "Tiling",
            WmProfile::Compact => "Compact",
        }
    }

    pub fn next(self) -> Self {
        match self {
            WmProfile::Desktop => WmProfile::Floating,
            WmProfile::Floating => WmProfile::Tiling,
            WmProfile::Tiling => WmProfile::Compact,
            WmProfile::Compact => WmProfile::Desktop,
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "desktop" | "mate" => Some(WmProfile::Desktop),
            "floating" | "openbox" => Some(WmProfile::Floating),
            "tiling" | "i3" | "i3wm" => Some(WmProfile::Tiling),
            "compact" | "fluxbox" => Some(WmProfile::Compact),
            _ => None,
        }
    }
}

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
    pub wm_profile: WmProfile,
    pub pending_action: Option<ClientAction>,
}

impl WaylandCompositor {
    pub fn new(kernel: &mut Kernel) -> Self {
        let initial_wm = kernel
            .vfs
            .read_file("/etc/thz-wm.conf")
            .ok()
            .and_then(|b| core::str::from_utf8(&b).ok().and_then(WmProfile::from_str))
            .unwrap_or(WmProfile::Desktop);
        if kernel.vfs.stat("/etc/thz-wm.conf").is_err() {
            let _ = kernel.vfs.write_file(
                "/etc/thz-wm.conf",
                format!("{}\n", initial_wm.name().to_ascii_lowercase()).as_bytes(),
                0o644,
                kernel.epoch_secs() * 1000,
            );
        }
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
            wm_profile: initial_wm,
            pending_action: None,
        };
        // Launch default desktop apps: Terminal + System Monitor (leaving left desktop icons visible)
        comp.spawn_terminal(kernel, 116, 58, 640, 460);
        comp.spawn_sysmon(kernel, 776, 58, 460, 460);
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

    pub fn spawn_bench(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let bench = BenchClient::new(kernel);
        self.add_window(kernel, x, y, w, h, WaylandClient::Bench(bench));
    }

    pub fn spawn_re(&mut self, kernel: &mut Kernel, path: &str, x: i32, y: i32, w: u32, h: u32) {
        let re = ReClient::open(path, kernel);
        self.add_window(kernel, x, y, w, h, WaylandClient::Reverse(re));
    }

    pub fn spawn_escpos(&mut self, kernel: &mut Kernel, x: i32, y: i32, w: u32, h: u32) {
        let pos = EscPosClient::open(kernel);
        self.add_window(kernel, x, y, w, h, WaylandClient::EscPos(pos));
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
            if ev.ch.map(|c| c.to_ascii_lowercase()) == Some('b') {
                if kernel.guardian.brake_active {
                    kernel.guardian.release_brake(&mut kernel.procs);
                } else {
                    kernel.guardian.engage_brake(&mut kernel.procs);
                }
                kernel.sync_dynamic_proc_and_sysctl();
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

        // Bottom taskbar clicks in Desktop mode (Show Desktop, window list, workspace pager)
        if self.wm_profile == WmProfile::Desktop && self.seat.pointer_y >= kernel.fb.height as i32 - 28 {
            let w = kernel.fb.width as i32;
            if (6..64).contains(&self.seat.pointer_x) {
                let any_visible = self
                    .windows
                    .iter()
                    .any(|win| win.toplevel.workspace == self.active_workspace && !win.toplevel.minimized);
                for win in &mut self.windows {
                    if win.toplevel.workspace == self.active_workspace {
                        win.toplevel.minimized = any_visible;
                    }
                }
                return;
            }
            // Workspace pager on bottom right
            let pager_x0 = w - 126;
            if self.seat.pointer_x >= pager_x0 && self.seat.pointer_x < w - 6 {
                let ws = ((self.seat.pointer_x - pager_x0) / 30) as usize;
                if ws < 4 {
                    self.active_workspace = ws;
                }
                return;
            }
            // Window list buttons (x: 72..pager_x0)
            let mut bx = 72;
            let mut clicked_idx = None;
            for (idx, win) in self.windows.iter().enumerate() {
                if win.toplevel.workspace != self.active_workspace {
                    continue;
                }
                if self.seat.pointer_x >= bx && self.seat.pointer_x < bx + 136 {
                    clicked_idx = Some(idx);
                    break;
                }
                bx += 142;
            }
            if let Some(idx) = clicked_idx {
                if self.windows[idx].toplevel.focused && !self.windows[idx].toplevel.minimized {
                    self.windows[idx].toplevel.minimized = true;
                } else {
                    self.focus_window_idx(idx);
                }
            }
            return;
        }

        // Panel bar clicks (top in Desktop/Floating/Tiling, bottom in Compact)
        let panel_y = if self.wm_profile == WmProfile::Compact {
            kernel.fb.height as i32 - PANEL_H
        } else {
            0
        };
        if self.seat.pointer_y >= panel_y && self.seat.pointer_y < panel_y + PANEL_H {
            if self.seat.pointer_x < 94 {
                self.launcher_open = !self.launcher_open;
                return;
            }
            // Workspace buttons in top/bottom bar only when not in Desktop mode (Desktop has pager at bottom)
            if self.wm_profile != WmProfile::Desktop && (102..222).contains(&self.seat.pointer_x) {
                let ws = ((self.seat.pointer_x - 102) / 30) as usize;
                if ws < 4 {
                    self.active_workspace = ws;
                    self.launcher_open = false;
                }
                return;
            }
            let wm_x0 = if self.wm_profile == WmProfile::Desktop { 102 } else { 230 };
            if (wm_x0..wm_x0 + 132).contains(&self.seat.pointer_x) {
                self.wm_profile = self.wm_profile.next();
                let ts = kernel.epoch_secs() * 1000;
                let _ = kernel.vfs.write_file(
                    "/etc/thz-wm.conf",
                    format!("{}\n", self.wm_profile.name().to_ascii_lowercase()).as_bytes(),
                    0o644,
                    ts,
                );
                return;
            }
            // Quick-launch panel buttons: +Term, +Files, +Edit, +Bench, +RE, [CG:OK/BRK]
            let qx0 = wm_x0 + 140;
            let off = (self.windows.len() as i32 % 5) * 24;
            if (qx0..qx0 + 60).contains(&self.seat.pointer_x) {
                self.spawn_terminal(kernel, 120 + off, 70 + off, 640, 440);
                return;
            }
            if (qx0 + 66..qx0 + 134).contains(&self.seat.pointer_x) {
                self.spawn_files(kernel, 140 + off, 80 + off, 560, 400);
                return;
            }
            if (qx0 + 140..qx0 + 200).contains(&self.seat.pointer_x) {
                self.spawn_editor(kernel, "/home/root/README.txt", 160 + off, 90 + off, 620, 420);
                return;
            }
            if (qx0 + 206..qx0 + 274).contains(&self.seat.pointer_x) {
                self.spawn_bench(kernel, 190 + off, 105 + off, 540, 380);
                return;
            }
            if (qx0 + 280..qx0 + 326).contains(&self.seat.pointer_x) {
                self.spawn_re(kernel, "/usr/share/samples/probe.elf", 160 + off, 90 + off, 600, 420);
                return;
            }
            if (qx0 + 332..qx0 + 406).contains(&self.seat.pointer_x) {
                if kernel.guardian.brake_active {
                    kernel.guardian.release_brake(&mut kernel.procs);
                } else {
                    kernel.guardian.engage_brake(&mut kernel.procs);
                }
                kernel.sync_dynamic_proc_and_sysctl();
                return;
            }
            self.launcher_open = false;
            return;
        }

        // Launcher dropdown clicks
        if self.launcher_open {
            if (6..250).contains(&self.seat.pointer_x) && (PANEL_H..PANEL_H + 9 * 26).contains(&self.seat.pointer_y) {
                let item = (self.seat.pointer_y - PANEL_H) / 26;
                self.launcher_open = false;
                let off = (self.windows.len() as i32 % 5) * 28;
                match item {
                    0 => self.spawn_terminal(kernel, 70 + off, 70 + off, 660, 440),
                    1 => self.spawn_files(kernel, 110 + off, 85 + off, 560, 400),
                    2 => self.spawn_editor(kernel, "/home/root/README.txt", 140 + off, 95 + off, 620, 420),
                    3 => self.spawn_sysmon(kernel, 180 + off, 105 + off, 480, 440),
                    4 => self.spawn_bench(kernel, 210 + off, 115 + off, 540, 380),
                    5 => self.spawn_re(kernel, "/usr/share/samples/probe.elf", 160 + off, 95 + off, 600, 420),
                    6 => self.spawn_escpos(kernel, 200 + off, 105 + off, 420, 440),
                    7 => self.pending_action = Some(ClientAction::SwitchVt(0)),
                    8 => self.pending_action = Some(ClientAction::Reboot),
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
                // Minimize button [_]
                if self.seat.pointer_x >= sx + sw - 76 && self.seat.pointer_x < sx + sw - 52 {
                    self.windows[last_idx].toplevel.minimized = true;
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
            return;
        }

        // Left-side desktop icons (2-column grid: x in 18..166)
        if (18..166).contains(&self.seat.pointer_x) && self.seat.pointer_y >= PANEL_H + 14 {
            let col = (self.seat.pointer_x - 18) / 74;
            let row = (self.seat.pointer_y - (PANEL_H + 14)) / 70;
            if col < 2 && row < 5 {
                let slot = col * 5 + row;
                let off = (self.windows.len() as i32 % 5) * 24;
                match slot {
                    0 => self.spawn_terminal(kernel, 120 + off, 70 + off, 640, 440),
                    1 => self.spawn_files(kernel, 140 + off, 80 + off, 560, 400),
                    2 => self.spawn_editor(kernel, "/home/root/README.txt", 160 + off, 90 + off, 620, 420),
                    3 => self.spawn_sysmon(kernel, 180 + off, 100 + off, 460, 440),
                    4 => self.spawn_bench(kernel, 190 + off, 105 + off, 540, 380),
                    5 => self.spawn_re(kernel, "/usr/share/samples/probe.elf", 160 + off, 90 + off, 600, 420),
                    6 => self.spawn_escpos(kernel, 200 + off, 105 + off, 420, 440),
                    _ => {}
                }
            }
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
        let off = (self.windows.len() as i32 % 5) * 24;
        match act {
            ClientAction::None => {}
            ClientAction::OpenFileInEditor(path) => {
                self.spawn_editor(kernel, &path, 150 + off, 95 + off, 620, 420);
            }
            ClientAction::LaunchApp(app) => {
                use thz_userland::AppLaunch;
                match app {
                    AppLaunch::Terminal => self.spawn_terminal(kernel, 120 + off, 70 + off, 640, 440),
                    AppLaunch::Files(dir) => {
                        self.spawn_files(kernel, 140 + off, 80 + off, 560, 400);
                        if let Some(d) = dir {
                            if let Some(last) = self.windows.last_mut() {
                                if let WaylandClient::Files(ref mut f) = last.client {
                                    f.cwd = d;
                                }
                            }
                        }
                    }
                    AppLaunch::Editor(file) => {
                        let p = file.unwrap_or_else(|| "/home/root/README.txt".into());
                        self.spawn_editor(kernel, &p, 160 + off, 90 + off, 620, 420);
                    }
                    AppLaunch::Sysmon => self.spawn_sysmon(kernel, 180 + off, 100 + off, 460, 440),
                    AppLaunch::Bench => self.spawn_bench(kernel, 190 + off, 105 + off, 540, 380),
                    AppLaunch::Reverse(file) => {
                        let p = file.unwrap_or_else(|| "/usr/share/samples/probe.elf".into());
                        self.spawn_re(kernel, &p, 160 + off, 90 + off, 600, 420);
                    }
                    AppLaunch::EscPos => self.spawn_escpos(kernel, 200 + off, 105 + off, 420, 440),
                }
            }
            other => {
                self.pending_action = Some(other);
            }
        }
    }

    pub fn render(&mut self, kernel: &mut Kernel, now_ms: f64) {
        // Sync WM profile from /etc/thz-wm.conf if changed via `thz-wm` CLI
        if let Ok(bytes) = kernel.vfs.read_file("/etc/thz-wm.conf") {
            if let Ok(s) = core::str::from_utf8(&bytes) {
                if let Some(p) = WmProfile::from_str(s) {
                    self.wm_profile = p;
                }
            }
        }

        // Rich ocean-blue to deep-indigo BSD desktop gradient wallpaper
        let w = kernel.fb.width as i32;
        let h = kernel.fb.height as i32;
        let bands = 16;
        let band_h = (h + bands - 1) / bands;
        for b in 0..bands {
            let r = (18 + b * 2) as u8;
            let g = (42 + b * 3) as u8;
            let bl = (86 + b * 4) as u8;
            kernel.fb.fill_rect(0, b * band_h, w, band_h, Color::rgb(r, g, bl));
        }

        // Left-side clickable desktop icons (2-column grid)
        let desktop_icons = [
            ("TERM", "thz-term", Color::rgb(42, 130, 198)),
            ("FILE", "thz-files", Color::rgb(214, 162, 62)),
            ("EDIT", "thz-edit", Color::rgb(78, 168, 112)),
            ("MON", "thz-sysmon", Color::rgb(142, 98, 196)),
            ("BNCH", "thz-bench", Color::rgb(54, 152, 168)),
            ("RE", "thz-re", Color::rgb(186, 82, 82)),
            ("POS", "thz-escpos", Color::rgb(168, 128, 72)),
        ];
        for (idx, (badge, label, col)) in desktop_icons.iter().enumerate() {
            let row = (idx % 5) as i32;
            let col_idx = (idx / 5) as i32;
            let ix = 20 + col_idx * 74;
            let iy = PANEL_H + 14 + row * 70;
            kernel.fb.fill_rect(ix + 6, iy, 54, 40, *col);
            kernel.fb.stroke_rect(ix + 6, iy, 54, 40, 1, Color::rgb(220, 232, 248));
            kernel.fb.draw_text(ix + 14, iy + 12, badge, Color::rgb(250, 252, 255), None);
            kernel.fb.draw_text(ix + 2, iy + 44, label, Color::rgb(235, 242, 252), None);
        }

        kernel.fb.draw_text(
            w - 290,
            h - 52,
            &format!("THZ-BSD 1.0 • Wayland ({})", self.wm_profile.name()),
            Color::rgb(168, 196, 232),
            None,
        );

        // Automatic tiling layout in Tiling mode
        if self.wm_profile == WmProfile::Tiling {
            let visible_indices: Vec<usize> = self
                .windows
                .iter()
                .enumerate()
                .filter(|(_, win)| win.toplevel.workspace == self.active_workspace && !win.toplevel.minimized)
                .map(|(i, _)| i)
                .collect();
            let count = visible_indices.len();
            if count > 0 {
                let usable_y = PANEL_H + 4;
                let usable_h = (h - PANEL_H - 8).max(160);
                let gap = 6;
                let tile_w = ((w - gap * (count as i32 + 1)) / count as i32).max(240) as u32;
                let tile_h = (usable_h - TITLEBAR_H).max(120) as u32;
                for (slot, win_idx) in visible_indices.into_iter().enumerate() {
                    let tx = gap + (slot as i32) * (tile_w as i32 + gap);
                    let win = &mut self.windows[win_idx];
                    win.surface.x = tx;
                    win.surface.y = usable_y;
                    if win.surface.width != tile_w || win.surface.height != tile_h {
                        win.surface.width = tile_w;
                        win.surface.height = tile_h;
                        win.surface.committed_pool.resize(tile_w, tile_h);
                    }
                }
            }
        }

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
                Color::rgb(46, 84, 138)
            } else {
                Color::rgb(28, 35, 48)
            };
            kernel.fb.fill_rect(sx, sy, sw, TITLEBAR_H, tb_col);
            kernel
                .fb
                .draw_text(sx + 10, sy + 6, &win.toplevel.title, Color::rgb(235, 240, 248), None);

            // Minimize [_], Maximize [+] & Close [X] buttons
            kernel.fb.fill_rect(sx + sw - 75, sy + 5, 20, 18, Color::rgb(48, 64, 88));
            kernel.fb.draw_text(sx + sw - 69, sy + 6, "_", Color::rgb(230, 236, 244), None);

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
                Color::rgb(104, 168, 244)
            } else {
                Color::rgb(48, 58, 76)
            };
            kernel.fb.stroke_rect(sx, sy, sw, TITLEBAR_H + sh, 1, border);
            kernel
                .fb
                .fill_rect(sx + sw - 8, sy + TITLEBAR_H + sh - 8, 6, 6, Color::rgb(110, 130, 160));
        }

        // BSD Panel (top in Desktop/Floating/Tiling, bottom in Compact)
        let panel_y = if self.wm_profile == WmProfile::Compact {
            h - PANEL_H
        } else {
            0
        };
        kernel.fb.fill_rect(0, panel_y, w, PANEL_H, Color::rgb(24, 30, 42));
        kernel.fb.fill_rect(0, panel_y + PANEL_H - 1, w, 1, Color::rgb(52, 66, 90));

        // Launcher button
        kernel.fb.fill_rect(6, panel_y + 4, 88, 22, Color::rgb(168, 48, 56));
        kernel.fb.draw_text(14, panel_y + 7, "THZ-BSD", Color::rgb(252, 244, 244), None);

        // Workspaces 1..4 in top/bottom bar only when not in Desktop mode
        if self.wm_profile != WmProfile::Desktop {
            for ws in 0..4 {
                let bx = 102 + (ws as i32) * 30;
                let bg = if ws == self.active_workspace {
                    Color::rgb(64, 112, 176)
                } else {
                    Color::rgb(36, 44, 58)
                };
                kernel.fb.fill_rect(bx, panel_y + 4, 26, 22, bg);
                kernel.fb.draw_text(bx + 9, panel_y + 7, &format!("{}", ws + 1), Color::rgb(235, 240, 248), None);
            }
        }

        // WM Profile switcher button
        let wm_x0 = if self.wm_profile == WmProfile::Desktop { 102 } else { 230 };
        kernel.fb.fill_rect(wm_x0, panel_y + 4, 132, 22, Color::rgb(44, 62, 86));
        kernel.fb.draw_text(
            wm_x0 + 8,
            panel_y + 7,
            &format!("WM: {}", self.wm_profile.name()),
            Color::rgb(220, 232, 246),
            None,
        );

        // Quick-launch app buttons + CpuGuardian pill
        let qx0 = wm_x0 + 140;
        for (dx, bw, lbl) in [
            (0, 60, "+Term"),
            (66, 68, "+Files"),
            (140, 60, "+Edit"),
            (206, 68, "+Bench"),
            (280, 46, "+RE"),
        ] {
            kernel.fb.fill_rect(qx0 + dx, panel_y + 4, bw, 22, Color::rgb(38, 52, 74));
            kernel.fb.draw_text(qx0 + dx + 6, panel_y + 7, lbl, Color::rgb(220, 235, 250), None);
        }
        let cg_bg = if kernel.guardian.brake_active {
            Color::rgb(184, 52, 52)
        } else {
            Color::rgb(38, 96, 68)
        };
        let cg_lbl = if kernel.guardian.brake_active { "[CG:BRK]" } else { "[CG:OK]" };
        kernel.fb.fill_rect(qx0 + 332, panel_y + 4, 74, 22, cg_bg);
        kernel.fb.draw_text(qx0 + 336, panel_y + 7, cg_lbl, Color::rgb(242, 248, 244), None);

        // Right-side sysctl telemetry (guarded against overlap on narrow widths)
        let used_kb = kernel.sysctl.get("vm.stats.used_kb").unwrap_or("0");
        let stats = format!(
            "procs:{} | mem:{}K | up:{}s | ttyv3",
            kernel.procs.count(),
            used_kb,
            kernel.uptime_secs()
        );
        let stats_x = w - (stats.len() as i32 * 8) - 12;
        if stats_x > qx0 + 414 {
            kernel
                .fb
                .draw_text(stats_x, panel_y + 7, &stats, Color::rgb(176, 192, 214), None);
        }

        // Bottom taskbar in Desktop mode (Show Desktop, window list, workspace pager)
        if self.wm_profile == WmProfile::Desktop {
            let by = h - 28;
            kernel.fb.fill_rect(0, by, w, 28, Color::rgb(22, 28, 39));
            kernel.fb.fill_rect(0, by, w, 1, Color::rgb(52, 66, 90));

            kernel.fb.fill_rect(6, by + 3, 58, 22, Color::rgb(42, 60, 84));
            kernel.fb.draw_text(14, by + 6, "Desk", Color::rgb(230, 238, 248), None);

            let mut bx = 72;
            let pager_x0 = w - 126;
            for win in &self.windows {
                if win.toplevel.workspace != self.active_workspace || bx + 136 >= pager_x0 {
                    continue;
                }
                let bg = if win.toplevel.focused && !win.toplevel.minimized {
                    Color::rgb(56, 96, 148)
                } else {
                    Color::rgb(34, 42, 56)
                };
                kernel.fb.fill_rect(bx, by + 3, 136, 22, bg);
                let mut label = win.toplevel.app_id.clone();
                if label.len() > 15 {
                    label.truncate(15);
                }
                kernel.fb.draw_text(bx + 8, by + 6, &label, Color::rgb(232, 238, 246), None);
                bx += 142;
            }

            for ws in 0..4 {
                let px = pager_x0 + (ws as i32) * 30;
                let bg = if ws == self.active_workspace {
                    Color::rgb(64, 112, 176)
                } else {
                    Color::rgb(36, 44, 58)
                };
                kernel.fb.fill_rect(px, by + 3, 26, 22, bg);
                kernel.fb.draw_text(px + 9, by + 6, &format!("{}", ws + 1), Color::rgb(235, 240, 248), None);
            }
        }

        // Launcher dropdown
        if self.launcher_open {
            let items = [
                "Terminal (thz-term)",
                "File Manager (thz-files)",
                "Text Editor (thz-edit)",
                "System Monitor (thz-sysmon)",
                "Benchmark Suite (thz-bench)",
                "Binary Inspector (thz-re)",
                "Thermal ESC/POS (thz-escpos)",
                "Switch to ttyv0 (VT1)",
                "Reboot System",
            ];
            let mh = (items.len() as i32) * 26 + 6;
            kernel.fb.fill_rect(6, PANEL_H, 244, mh, Color::rgb(26, 33, 46));
            kernel.fb.stroke_rect(6, PANEL_H, 244, mh, 1, Color::rgb(78, 98, 128));
            for (i, label) in items.iter().enumerate() {
                kernel.fb.draw_text(
                    16,
                    PANEL_H + 5 + (i as i32) * 26,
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
