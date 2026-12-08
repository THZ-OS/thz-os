#![cfg_attr(not(test), no_std)]

//! Shared ABI definitions for THZ-BSD: boot handoff, input events,
//! POSIX/BSD error numbers, syscall identifiers, and VMM telemetry.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Key modifier bitflags passed from the VMM host to the kernel.
pub mod key_mod {
    pub const SHIFT: u32 = 1 << 0;
    pub const CTRL: u32 = 1 << 1;
    pub const ALT: u32 = 1 << 2;
    pub const META: u32 = 1 << 3;
}

/// Mouse button bitflags passed from the VMM host to the kernel/compositor.
pub mod mouse_btn {
    pub const LEFT: u32 = 1 << 0;
    pub const RIGHT: u32 = 1 << 1;
    pub const MIDDLE: u32 = 1 << 2;
}

/// Logical keycodes (aligned with DOM / USB HID-inspired constants).
pub mod keycode {
    pub const ENTER: u32 = 13;
    pub const BACKSPACE: u32 = 8;
    pub const TAB: u32 = 9;
    pub const ESC: u32 = 27;
    pub const DELETE: u32 = 0x1001;
    pub const UP: u32 = 0x1002;
    pub const DOWN: u32 = 0x1003;
    pub const LEFT: u32 = 0x1004;
    pub const RIGHT: u32 = 0x1005;
    pub const HOME: u32 = 0x1006;
    pub const END: u32 = 0x1007;
    pub const PAGE_UP: u32 = 0x1008;
    pub const PAGE_DOWN: u32 = 0x1009;
    pub const F1: u32 = 0x1011;
    pub const F2: u32 = 0x1012;
    pub const F3: u32 = 0x1013;
    pub const F4: u32 = 0x1014;
    pub const F5: u32 = 0x1015;
    pub const F11: u32 = 0x101B;
    pub const F12: u32 = 0x101C;
}

/// Boot configuration handed off from `thz-boot` (`loader(8)`) to `thz-kernel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootInfo {
    pub fb_width: u32,
    pub fb_height: u32,
    pub phys_mem_kb: u32,
    pub single_user: bool,
    pub verbose: bool,
    pub cmdline: String,
    pub loader_env: Vec<(String, String)>,
    pub seed: u64,
    pub epoch_ms: u64,
    pub arch: String,
    pub platform: String,
}

impl Default for BootInfo {
    fn default() -> Self {
        Self {
            fb_width: 1280,
            fb_height: 800,
            phys_mem_kb: 262_144, // 256 MiB virtualized RAM
            single_user: false,
            verbose: false,
            cmdline: String::from("boot_multi=YES"),
            loader_env: Vec::new(),
            seed: 0x5448_5A42_5344_0001,
            epoch_ms: 1_764_662_400_000,
            arch: String::from("wasm32"),
            platform: String::from("WASM-VMM"),
        }
    }
}

/// Keyboard input event delivered by the VMM host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub keycode: u32,
    pub ch: Option<char>,
    pub modifiers: u32,
    pub pressed: bool,
}

impl KeyEvent {
    pub fn has_ctrl(&self) -> bool {
        (self.modifiers & key_mod::CTRL) != 0
    }
    pub fn has_shift(&self) -> bool {
        (self.modifiers & key_mod::SHIFT) != 0
    }
    pub fn has_alt(&self) -> bool {
        (self.modifiers & key_mod::ALT) != 0
    }
    pub fn has_meta(&self) -> bool {
        (self.modifiers & key_mod::META) != 0
    }
}

/// Pointer/mouse input event delivered by the VMM host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub x: i32,
    pub y: i32,
    pub buttons: u32,
    pub wheel_y: i32,
}

/// Standard POSIX / BSD error numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Errno {
    EPERM = 1,
    ENOENT = 2,
    ESRCH = 3,
    EINTR = 4,
    EIO = 5,
    EBADF = 9,
    ENOMEM = 12,
    EACCES = 13,
    EEXIST = 17,
    ENOTDIR = 20,
    EISDIR = 21,
    EINVAL = 22,
    EMFILE = 24,
    EPIPE = 32,
    ENOSYS = 38,
    ENOTEMPTY = 39,
}

impl Errno {
    pub fn as_str(self) -> &'static str {
        match self {
            Errno::EPERM => "Operation not permitted",
            Errno::ENOENT => "No such file or directory",
            Errno::ESRCH => "No such process",
            Errno::EINTR => "Interrupted system call",
            Errno::EIO => "Input/output error",
            Errno::EBADF => "Bad file descriptor",
            Errno::ENOMEM => "Cannot allocate memory",
            Errno::EACCES => "Permission denied",
            Errno::EEXIST => "File exists",
            Errno::ENOTDIR => "Not a directory",
            Errno::EISDIR => "Is a directory",
            Errno::EINVAL => "Invalid argument",
            Errno::EMFILE => "Too many open files",
            Errno::EPIPE => "Broken pipe",
            Errno::ENOSYS => "Function not implemented",
            Errno::ENOTEMPTY => "Directory not empty",
        }
    }
}

impl fmt::Display for Errno {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Kernel system call numbers tracked by `Kernel` telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Syscall {
    Read = 3,
    Write = 4,
    Open = 5,
    Close = 6,
    Stat = 188,
    Getdents = 272,
    Mkdir = 136,
    Unlink = 10,
    Pipe = 42,
    Spawn = 59,
    Kill = 37,
    Sysctl = 202,
    Ioctl = 54,
    ClockGettime = 232,
    WaylandConnect = 500,
}

/// VM execution state exposed in telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum VmState {
    Bootloader = 0,
    KernelBoot = 1,
    Running = 2,
    Halted = 3,
}

/// Live OS telemetry read by the browser VMM host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Telemetry {
    pub state: u32,
    pub pid_count: u32,
    pub mem_used_kb: u32,
    pub mem_total_kb: u32,
    pub syscalls_total: u32,
    pub compositor_active: u32,
    pub uptime_secs: u32,
    pub active_vt: u32,
}
