#![cfg_attr(not(test), no_std)]

//! Interactive Stage-2 BSD `loader(8)` rendered directly to `Framebuffer`.

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use thz_abi::{keycode, BootInfo, KeyEvent};
use thz_kernel::fb::{Color, Framebuffer};
use thz_kernel::font::{GLYPH_H, GLYPH_W};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderMode {
    Menu,
    Prompt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BootDecision {
    Pending,
    Boot(BootInfo),
    Reboot,
}

pub struct Bootloader {
    pub mode: LoaderMode,
    pub countdown_secs: u32,
    pub autoboot_active: bool,
    pub verbose: bool,
    pub single_user: bool,
    pub start_ms: f64,
    pub last_sec_tick_ms: f64,
    pub env: BTreeMap<String, String>,
    pub prompt_input: String,
    pub prompt_log: Vec<String>,
    pub fb_width: u32,
    pub fb_height: u32,
    pub seed: u64,
    pub epoch_ms: u64,
    pub dirty: bool,
    pending_boot: Option<BootInfo>,
    pending_reboot: bool,
}

impl Bootloader {
    pub fn new(fb_width: u32, fb_height: u32, seed: u64, epoch_ms: u64, now_ms: f64) -> Self {
        let mut env = BTreeMap::new();
        env.insert("autoboot_delay".into(), "5".into());
        env.insert("kernel".into(), "/boot/kernel/kernel".into());
        env.insert("beastie_theme".into(), "THZ".into());
        env.insert("wayland_enable".into(), "YES".into());
        env.insert("hw.physmem_kb".into(), "262144".into());

        Self {
            mode: LoaderMode::Menu,
            countdown_secs: 5,
            autoboot_active: true,
            verbose: false,
            single_user: false,
            start_ms: now_ms,
            last_sec_tick_ms: now_ms,
            env,
            prompt_input: String::new(),
            prompt_log: vec![
                "THZ-BSD/wasm32 bootstrap loader, Revision 1.0".into(),
                "Type '?' or 'help' for a list of commands, 'boot' to start kernel.".into(),
            ],
            fb_width,
            fb_height,
            seed,
            epoch_ms,
            dirty: true,
            pending_boot: None,
            pending_reboot: false,
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.fb_width = w;
        self.fb_height = h;
        self.dirty = true;
    }

    pub fn tick(&mut self, now_ms: f64) -> BootDecision {
        if self.pending_reboot {
            self.pending_reboot = false;
            return BootDecision::Reboot;
        }
        if let Some(info) = self.pending_boot.take() {
            return BootDecision::Boot(info);
        }
        if self.mode == LoaderMode::Menu && self.autoboot_active {
            if now_ms - self.last_sec_tick_ms >= 1000.0 {
                self.last_sec_tick_ms = now_ms;
                if self.countdown_secs > 1 {
                    self.countdown_secs -= 1;
                    self.dirty = true;
                } else {
                    self.countdown_secs = 0;
                    return BootDecision::Boot(self.build_boot_info());
                }
            }
        }
        BootDecision::Pending
    }

    pub fn handle_key(&mut self, ev: KeyEvent) {
        if !ev.pressed {
            return;
        }
        match self.mode {
            LoaderMode::Menu => {
                // Any key pauses autoboot countdown unless Enter/1/2
                match ev.ch {
                    Some('1') => {
                        self.single_user = false;
                        self.pending_boot = Some(self.build_boot_info());
                    }
                    Some('2') => {
                        self.single_user = true;
                        self.pending_boot = Some(self.build_boot_info());
                    }
                    Some('3') => {
                        self.autoboot_active = false;
                        self.mode = LoaderMode::Prompt;
                        self.dirty = true;
                    }
                    Some('4') => {
                        self.pending_reboot = true;
                    }
                    Some('5') | Some('v') | Some('V') => {
                        self.autoboot_active = false;
                        self.verbose = !self.verbose;
                        self.dirty = true;
                    }
                    _ => {
                        if ev.keycode == keycode::ENTER {
                            self.pending_boot = Some(self.build_boot_info());
                        } else if ev.keycode == keycode::ESC {
                            self.autoboot_active = false;
                            self.mode = LoaderMode::Prompt;
                            self.dirty = true;
                        } else {
                            self.autoboot_active = false;
                            self.dirty = true;
                        }
                    }
                }
            }
            LoaderMode::Prompt => {
                if ev.keycode == keycode::ENTER {
                    let cmd = self.prompt_input.trim().to_string();
                    self.prompt_input.clear();
                    self.prompt_log.push(format!("OK {}", cmd));
                    self.exec_prompt_cmd(&cmd);
                    if self.prompt_log.len() > 28 {
                        let excess = self.prompt_log.len() - 28;
                        self.prompt_log.drain(0..excess);
                    }
                    self.dirty = true;
                } else if ev.keycode == keycode::BACKSPACE {
                    self.prompt_input.pop();
                    self.dirty = true;
                } else if let Some(c) = ev.ch {
                    if !c.is_control() {
                        self.prompt_input.push(c);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn exec_prompt_cmd(&mut self, cmd: &str) {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return;
        }
        match parts[0] {
            "help" | "?" => {
                self.prompt_log.push("Available loader(8) commands:".into());
                self.prompt_log.push("  boot [-s] [-v]    Boot THZ-BSD kernel".into());
                self.prompt_log.push("  ls                List /boot files".into());
                self.prompt_log.push("  show              Show loader environment".into());
                self.prompt_log.push("  set <k>=<v>       Set loader variable".into());
                self.prompt_log.push("  unset <k>         Unset loader variable".into());
                self.prompt_log.push("  menu              Return to beastie boot menu".into());
                self.prompt_log.push("  reboot            Reset virtual machine".into());
            }
            "ls" => {
                self.prompt_log.push("d  /boot/kernel".into());
                self.prompt_log.push("-  /boot/loader.conf".into());
                self.prompt_log.push("-  /boot/kernel/kernel (THZ-BSD wasm32)".into());
            }
            "show" => {
                let items: Vec<String> = self
                    .env
                    .iter()
                    .map(|(k, v)| format!("{}={}", k, v))
                    .collect();
                for line in items {
                    self.prompt_log.push(line);
                }
            }
            "set" => {
                if let Some(arg) = parts.get(1) {
                    if let Some((k, v)) = arg.split_once('=') {
                        self.env.insert(k.to_string(), v.to_string());
                        self.prompt_log.push(format!("set {}={}", k, v));
                    } else {
                        self.prompt_log.push("usage: set key=value".into());
                    }
                }
            }
            "unset" => {
                if let Some(k) = parts.get(1) {
                    self.env.remove(*k);
                }
            }
            "menu" => {
                self.mode = LoaderMode::Menu;
            }
            "reboot" => {
                self.pending_reboot = true;
            }
            "boot" => {
                for flag in &parts[1..] {
                    if *flag == "-s" {
                        self.single_user = true;
                    } else if *flag == "-v" {
                        self.verbose = true;
                    }
                }
                self.pending_boot = Some(self.build_boot_info());
            }
            other => {
                self.prompt_log.push(format!("Unknown command: '{}'", other));
            }
        }
    }

    pub fn build_boot_info(&self) -> BootInfo {
        let mut flags = Vec::new();
        if self.single_user {
            flags.push("boot_single=YES");
        } else {
            flags.push("boot_multi=YES");
        }
        if self.verbose {
            flags.push("boot_verbose=YES");
        }
        BootInfo {
            fb_width: self.fb_width,
            fb_height: self.fb_height,
            phys_mem_kb: 262_144,
            single_user: self.single_user,
            verbose: self.verbose,
            cmdline: flags.join(" "),
            loader_env: self.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            seed: self.seed,
            epoch_ms: self.epoch_ms,
            arch: String::from("wasm32"),
            platform: String::from("WASM-VMM"),
        }
    }

    pub fn render(&mut self, fb: &mut Framebuffer) {
        let bg = Color::rgb(10, 14, 22);
        let fg = Color::rgb(215, 222, 232);
        let red = Color::rgb(225, 76, 82);
        let cyan = Color::rgb(92, 198, 224);
        let yellow = Color::rgb(236, 198, 96);
        let dim = Color::rgb(125, 138, 158);

        fb.clear(bg);

        match self.mode {
            LoaderMode::Menu => {
                let ox = ((fb.width as i32) - 76 * (GLYPH_W as i32)).max(16) / 2;
                let oy = ((fb.height as i32) - 24 * (GLYPH_H as i32)).max(16) / 2;
                let line_h = GLYPH_H as i32;

                fb.draw_text(
                    ox,
                    oy,
                    "THZ-BSD/wasm32 Bootstrap Loader, Revision 1.0",
                    cyan,
                    None,
                );

                // Box-drawn menu on the left
                let menu = [
                    "┌──────────────────────────────────────────┐",
                    "│            Welcome to THZ-BSD            │",
                    "├──────────────────────────────────────────┤",
                    "│  1. Boot Multi User [Enter]              │",
                    "│  2. Boot Single User                     │",
                    "│  3. Escape to loader prompt              │",
                    "│  4. Reboot                               │",
                    "├──────────────────────────────────────────┤",
                    "│  Options:                                │",
                    if self.verbose {
                        "│  5. Verbose.............. [On]           │"
                    } else {
                        "│  5. Verbose.............. [Off]          │"
                    },
                    "│                                          │",
                    "└──────────────────────────────────────────┘",
                ];
                for (i, row) in menu.iter().enumerate() {
                    fb.draw_text(ox, oy + (2 + i as i32) * line_h, row, fg, None);
                }

                // Beastie-inspired THZ-BSD ASCII daemon on the right
                let beastie = [
                    "   ,        ,",
                    "  /(        )`",
                    "  \\ \\___   / |",
                    "  /- _  `-/  '",
                    " (/\\/ \\ \\   /\\",
                    " / /   | `    \\",
                    " O O   ) /    |",
                    " `-^--'`<     '",
                    "(_.)  _  )   /",
                    " `.___/`    /",
                    "   `-----' /",
                    "<----.  __/  \\",
                    "<----|===O)))==) \\",
                    "<----'  `--' `.__,'",
                ];
                let bx = ox + 46 * (GLYPH_W as i32);
                for (i, row) in beastie.iter().enumerate() {
                    fb.draw_text(bx, oy + (2 + i as i32) * line_h, row, red, None);
                }

                let status_y = oy + 17 * line_h;
                if self.autoboot_active {
                    let msg = format!(
                        "Autoboot in {} seconds, hit [Enter] to boot or any key to pause...",
                        self.countdown_secs
                    );
                    fb.draw_text(ox, status_y, &msg, yellow, None);
                } else {
                    fb.draw_text(
                        ox,
                        status_y,
                        "Autoboot paused. Press [Enter] or [1] to boot.",
                        yellow,
                        None,
                    );
                }

                fb.draw_text(
                    ox,
                    status_y + 2 * line_h,
                    "Kernel: /boot/kernel/kernel | Wayland: Enabled | Memory: 256 MB",
                    dim,
                    None,
                );
            }
            LoaderMode::Prompt => {
                let ox = 24;
                let mut y = 24;
                let line_h = GLYPH_H as i32 + 2;
                for line in &self.prompt_log {
                    fb.draw_text(ox, y, line, fg, None);
                    y += line_h;
                }
                let prompt_line = format!("OK {}_", self.prompt_input);
                fb.draw_text(ox, y + 4, &prompt_line, cyan, None);
            }
        }
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autoboot_countdown_produces_boot_info() {
        let mut bl = Bootloader::new(1280, 800, 42, 1000, 0.0);
        for sec in 1..=5 {
            let d = bl.tick(sec as f64 * 1000.0);
            if sec < 5 {
                assert_eq!(d, BootDecision::Pending);
            } else {
                assert!(matches!(d, BootDecision::Boot(_)));
            }
        }
    }

    #[test]
    fn loader_prompt_boot_single_user() {
        let mut bl = Bootloader::new(1280, 800, 42, 1000, 0.0);
        bl.handle_key(KeyEvent {
            keycode: 51,
            ch: Some('3'),
            modifiers: 0,
            pressed: true,
        });
        assert_eq!(bl.mode, LoaderMode::Prompt);
        for ch in "boot -s".chars() {
            bl.handle_key(KeyEvent {
                keycode: ch as u32,
                ch: Some(ch),
                modifiers: 0,
                pressed: true,
            });
        }
        bl.handle_key(KeyEvent {
            keycode: keycode::ENTER,
            ch: None,
            modifiers: 0,
            pressed: true,
        });
        match bl.tick(100.0) {
            BootDecision::Boot(info) => assert!(info.single_user),
            other => panic!("expected boot, got {:?}", other),
        }
    }
}
