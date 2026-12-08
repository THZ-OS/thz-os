//! Native `wl_shm` Wayland clients running inside THZ-BSD.

pub mod bench;
pub mod editor;
pub mod escpos;
pub mod files;
pub mod re;
pub mod sysmon;
pub mod terminal;

use alloc::format;
use alloc::string::String;
use thz_abi::KeyEvent;
use thz_kernel::Kernel;

use crate::protocol::WlShmPool;

use thz_userland::AppLaunch;

pub enum ClientAction {
    None,
    OpenFileInEditor(String),
    LaunchApp(AppLaunch),
    SwitchVt(usize),
    Reboot,
    Halt,
}

pub enum WaylandClient {
    Terminal(terminal::TerminalClient),
    Files(files::FilesClient),
    Editor(editor::EditorClient),
    Sysmon(sysmon::SysmonClient),
    Bench(bench::BenchClient),
    Reverse(re::ReClient),
    EscPos(escpos::EscPosClient),
}

impl WaylandClient {
    pub fn app_id(&self) -> &'static str {
        match self {
            WaylandClient::Terminal(_) => "thz-term",
            WaylandClient::Files(_) => "thz-files",
            WaylandClient::Editor(_) => "thz-edit",
            WaylandClient::Sysmon(_) => "thz-sysmon",
            WaylandClient::Bench(_) => "thz-bench",
            WaylandClient::Reverse(_) => "thz-re",
            WaylandClient::EscPos(_) => "thz-escpos",
        }
    }

    pub fn title(&self) -> String {
        match self {
            WaylandClient::Terminal(c) => format!("thz-term — {}", c.shell.cwd),
            WaylandClient::Files(c) => format!("thz-files — {}", c.cwd),
            WaylandClient::Editor(c) => {
                let star = if c.modified { "*" } else { "" };
                format!("thz-edit — {}{}", c.file_path, star)
            }
            WaylandClient::Sysmon(_) => "thz-sysmon — System Monitor".into(),
            WaylandClient::Bench(_) => "thz-bench — Benchmark Suite".into(),
            WaylandClient::Reverse(c) => format!("thz-re — {}", c.target_path),
            WaylandClient::EscPos(_) => "thz-escpos — Thermal Spool".into(),
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent, kernel: &mut Kernel) -> ClientAction {
        match self {
            WaylandClient::Terminal(c) => c.handle_key(ev, kernel),
            WaylandClient::Files(c) => c.handle_key(ev, kernel),
            WaylandClient::Editor(c) => c.handle_key(ev, kernel),
            WaylandClient::Sysmon(_) | WaylandClient::Bench(_) => ClientAction::None,
            WaylandClient::Reverse(c) => c.handle_key(ev),
            WaylandClient::EscPos(c) => c.handle_key(ev),
        }
    }

    pub fn handle_click(&mut self, lx: i32, ly: i32, wheel_y: i32, kernel: &mut Kernel) -> ClientAction {
        match self {
            WaylandClient::Terminal(c) => {
                c.handle_wheel(wheel_y);
                ClientAction::None
            }
            WaylandClient::Files(c) => c.handle_click(lx, ly, kernel),
            WaylandClient::Editor(c) => c.handle_click(lx, ly, kernel),
            WaylandClient::Sysmon(_) => ClientAction::None,
            WaylandClient::Bench(c) => c.handle_click(lx, ly, kernel),
            WaylandClient::Reverse(c) => c.handle_click(lx, ly, kernel),
            WaylandClient::EscPos(c) => c.handle_click(lx, ly, kernel),
        }
    }

    pub fn paste_text(&mut self, text: &str, kernel: &mut Kernel) {
        match self {
            WaylandClient::Terminal(c) => c.paste_text(text, kernel),
            WaylandClient::Editor(c) => c.paste_text(text),
            _ => {}
        }
    }

    pub fn render(&mut self, pool: &mut WlShmPool, kernel: &Kernel, now_ms: f64, focused: bool) {
        match self {
            WaylandClient::Terminal(c) => c.render(pool, focused),
            WaylandClient::Files(c) => c.render(pool, kernel),
            WaylandClient::Editor(c) => c.render(pool, focused),
            WaylandClient::Sysmon(c) => c.render(pool, kernel, now_ms),
            WaylandClient::Bench(c) => c.render(pool, kernel),
            WaylandClient::Reverse(c) => c.render(pool, kernel),
            WaylandClient::EscPos(c) => c.render(pool, kernel),
        }
    }
}
