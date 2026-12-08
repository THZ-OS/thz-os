//! WebAssembly VMM entry point (`cdylib`) for THZ-BSD.

use std::alloc::{alloc, dealloc, Layout};
use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn host_now_ms() -> f64;
}

fn platform_now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { host_now_ms() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        let start = START.get_or_init(Instant::now);
        start.elapsed().as_secs_f64() * 1000.0
    }
}

use thz_abi::{keycode, BootInfo, KeyEvent, MouseEvent, Telemetry, VmState};
use thz_boot::{BootDecision, Bootloader};
use thz_kernel::fb::Framebuffer;
use thz_kernel::Kernel;
use thz_userland::{run_init, ShellAction, ShellSession};
use thz_wayland::{ClientAction, WaylandCompositor};

pub struct VmInstance {
    pub state: VmState,
    pub boot_fb: Framebuffer,
    pub bootloader: Bootloader,
    pub kernel: Option<Kernel>,
    pub compositor: Option<WaylandCompositor>,
    pub vt_shells: [ShellSession; 2],
    pub vt_inputs: [String; 2],
    pub snapshot_buf: Vec<u8>,
    pub pending_snapshot: Option<Vec<u8>>,
    pub last_width: u32,
    pub last_height: u32,
    pub last_seed: u64,
    pub last_epoch_ms: u64,
    pub last_now_ms: f64,
}

impl VmInstance {
    pub fn new(width: u32, height: u32, seed: u64, epoch_ms: f64) -> Self {
        let w = width.max(640);
        let h = height.max(400);
        let boot_fb = Framebuffer::new(w, h);
        let bootloader = Bootloader::new(w, h, seed, epoch_ms as u64, 0.0);
        Self {
            state: VmState::Bootloader,
            boot_fb,
            bootloader,
            kernel: None,
            compositor: None,
            vt_shells: [ShellSession::new(), ShellSession::new()],
            vt_inputs: [String::new(), String::new()],
            snapshot_buf: Vec::new(),
            pending_snapshot: None,
            last_width: w,
            last_height: h,
            last_seed: seed,
            last_epoch_ms: epoch_ms as u64,
            last_now_ms: 0.0,
        }
    }

    pub fn boot_kernel(&mut self, mut info: BootInfo, now_ms: f64) {
        info.fb_width = self.last_width;
        info.fb_height = self.last_height;
        let mut kernel = Kernel::boot(info.clone(), now_ms);
        kernel.clock_fn = Some(platform_now_ms);
        if let Some(snap) = self.pending_snapshot.take() {
            let _ = kernel.vfs.import_snapshot(&snap, kernel.epoch_secs() * 1000);
        }
        run_init(&mut kernel);

        // Print initial shell prompt on ttyv0 & ttyv1
        for i in 0..2 {
            let prompt = self.vt_shells[i].prompt();
            kernel.vts[i].write_str(&format!("\n\x1b[1;32m{}\x1b[0m", prompt));
        }

        let comp = if !info.single_user {
            Some(WaylandCompositor::new(&mut kernel))
        } else {
            None
        };

        self.kernel = Some(kernel);
        self.compositor = comp;
        self.state = VmState::Running;
    }

    pub fn tick(&mut self, now_ms: f64) -> u32 {
        self.last_now_ms = now_ms;
        match self.state {
            VmState::Bootloader => {
                match self.bootloader.tick(now_ms) {
                    BootDecision::Pending => {
                        if self.bootloader.dirty {
                            self.bootloader.render(&mut self.boot_fb);
                        }
                    }
                    BootDecision::Boot(info) => {
                        self.boot_kernel(info, now_ms);
                    }
                    BootDecision::Reboot => {
                        self.reboot(false);
                    }
                }
                let d = self.boot_fb.dirty;
                self.boot_fb.dirty = false;
                u32::from(d)
            }
            VmState::Running => {
                let mut do_reboot = false;
                let mut do_halt = false;
                if let Some(ref mut k) = self.kernel {
                    k.tick(now_ms);
                    if k.active_vt == 3 && k.wayland_active {
                        if let Some(ref mut comp) = self.compositor {
                            comp.render(k, now_ms);
                            if let Some(act) = comp.pending_action.take() {
                                match act {
                                    ClientAction::SwitchVt(vt) => {
                                        let _ = k.switch_vt(vt);
                                    }
                                    ClientAction::Reboot => do_reboot = true,
                                    ClientAction::Halt => do_halt = true,
                                    _ => {}
                                }
                            }
                        } else {
                            k.render_active_vt();
                        }
                    } else {
                        k.render_active_vt();
                    }
                    let d = k.fb.dirty;
                    k.fb.dirty = false;
                    if do_reboot {
                        self.reboot(false);
                        return 1;
                    }
                    if do_halt {
                        self.state = VmState::Halted;
                        return 1;
                    }
                    return u32::from(d);
                }
                0
            }
            _ => 0,
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(640);
        let h = h.max(400);
        self.last_width = w;
        self.last_height = h;
        self.boot_fb.resize(w, h);
        self.bootloader.resize(w, h);
        if let Some(ref mut k) = self.kernel {
            k.resize(w, h);
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent) {
        if !ev.pressed {
            return;
        }
        // Alt+F1..F4 switches VTs globally when running
        if self.state == VmState::Running && ev.has_alt() {
            match ev.keycode {
                keycode::F1 => {
                    if let Some(ref mut k) = self.kernel {
                        let _ = k.switch_vt(0);
                    }
                    return;
                }
                keycode::F2 => {
                    if let Some(ref mut k) = self.kernel {
                        let _ = k.switch_vt(1);
                    }
                    return;
                }
                keycode::F3 => {
                    if let Some(ref mut k) = self.kernel {
                        let _ = k.switch_vt(2);
                    }
                    return;
                }
                keycode::F4 => {
                    if let Some(ref mut k) = self.kernel {
                        let _ = k.switch_vt(3);
                    }
                    return;
                }
                _ => {}
            }
        }

        match self.state {
            VmState::Bootloader => {
                self.bootloader.handle_key(ev);
            }
            VmState::Running => {
                let mut do_reboot = false;
                let mut do_halt = false;
                if let Some(ref mut k) = self.kernel {
                    if k.active_vt == 3 && k.wayland_active {
                        if let Some(ref mut comp) = self.compositor {
                            comp.handle_key(ev, k);
                        }
                    } else if k.active_vt < 2 {
                        let vt_idx = k.active_vt;
                        match ev.keycode {
                            keycode::ENTER => {
                                let line = self.vt_inputs[vt_idx].clone();
                                self.vt_inputs[vt_idx].clear();
                                k.vts[vt_idx].write_char('\n');
                                let res = self.vt_shells[vt_idx].execute_line(&line, k);
                                if !res.output.is_empty() {
                                    k.vts[vt_idx].write_str(&res.output);
                                    if !res.output.ends_with('\n') {
                                        k.vts[vt_idx].write_char('\n');
                                    }
                                }
                                match res.action {
                                    Some(ShellAction::StartWayland) | Some(ShellAction::LaunchApp(_)) => {
                                        if self.compositor.is_none() {
                                            self.compositor = Some(WaylandCompositor::new(k));
                                        }
                                        k.wayland_active = true;
                                        k.active_vt = 3;
                                    }
                                    Some(ShellAction::Reboot) => do_reboot = true,
                                    Some(ShellAction::Halt) => do_halt = true,
                                    None => {}
                                }
                                let p = self.vt_shells[vt_idx].prompt();
                                k.vts[vt_idx].write_str(&format!("\x1b[1;32m{}\x1b[0m", p));
                            }
                            keycode::BACKSPACE => {
                                if self.vt_inputs[vt_idx].pop().is_some() {
                                    k.vts[vt_idx].write_str("\x08 \x08");
                                }
                            }
                            _ => {
                                if let Some(c) = ev.ch {
                                    if !c.is_control() {
                                        self.vt_inputs[vt_idx].push(c);
                                        k.vts[vt_idx].write_char(c);
                                    }
                                }
                            }
                        }
                    }
                }
                if do_reboot {
                    self.reboot(false);
                } else if do_halt {
                    self.state = VmState::Halted;
                }
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, ev: MouseEvent) {
        if self.state == VmState::Running {
            if let Some(ref mut k) = self.kernel {
                if k.active_vt == 3 && k.wayland_active {
                    if let Some(ref mut comp) = self.compositor {
                        comp.handle_mouse(ev, k);
                    }
                }
            }
        }
    }

    pub fn reboot(&mut self, single_user: bool) {
        let mut bl = Bootloader::new(
            self.last_width,
            self.last_height,
            self.last_seed,
            self.last_epoch_ms,
            self.last_now_ms,
        );
        bl.single_user = single_user;
        self.bootloader = bl;
        self.kernel = None;
        self.compositor = None;
        self.vt_shells = [ShellSession::new(), ShellSession::new()];
        self.vt_inputs = [String::new(), String::new()];
        self.state = VmState::Bootloader;
    }

    pub fn fb_ref(&self) -> &Framebuffer {
        if let Some(ref k) = self.kernel {
            &k.fb
        } else {
            &self.boot_fb
        }
    }
}

thread_local! {
    static VM: RefCell<Option<VmInstance>> = const { RefCell::new(None) };
}

fn with_vm<R>(f: impl FnOnce(&mut VmInstance) -> R) -> Option<R> {
    VM.with(|cell| cell.borrow_mut().as_mut().map(f))
}

#[no_mangle]
pub extern "C" fn vm_init(width: u32, height: u32, seed: u64, epoch_ms: f64) {
    VM.with(|cell| {
        *cell.borrow_mut() = Some(VmInstance::new(width, height, seed, epoch_ms));
    });
}

#[no_mangle]
pub extern "C" fn vm_tick(now_ms: f64) -> u32 {
    with_vm(|vm| vm.tick(now_ms)).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_resize(width: u32, height: u32) {
    with_vm(|vm| vm.resize(width, height));
}

#[no_mangle]
pub extern "C" fn vm_key_event(keycode: u32, ch: u32, modifiers: u32, pressed: u32) {
    let ev = KeyEvent {
        keycode,
        ch: if ch == 0 { None } else { char::from_u32(ch) },
        modifiers,
        pressed: pressed != 0,
    };
    with_vm(|vm| vm.handle_key(ev));
}

#[no_mangle]
pub extern "C" fn vm_mouse_event(x: i32, y: i32, buttons: u32, wheel_y: i32) {
    let ev = MouseEvent {
        x,
        y,
        buttons,
        wheel_y,
    };
    with_vm(|vm| vm.handle_mouse(ev));
}

#[no_mangle]
pub extern "C" fn vm_fb_ptr() -> *const u8 {
    with_vm(|vm| vm.fb_ref().data.as_ptr()).unwrap_or(core::ptr::null())
}

#[no_mangle]
pub extern "C" fn vm_fb_width() -> u32 {
    with_vm(|vm| vm.fb_ref().width).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_fb_height() -> u32 {
    with_vm(|vm| vm.fb_ref().height).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_fb_len() -> usize {
    with_vm(|vm| vm.fb_ref().data.len()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_serial_read(buf_ptr: *mut u8, max_len: usize) -> usize {
    if buf_ptr.is_null() || max_len == 0 {
        return 0;
    }
    with_vm(|vm| {
        if let Some(ref mut k) = vm.kernel {
            let bytes = k.read_serial(max_len);
            unsafe {
                core::ptr::copy_nonoverlapping(bytes.as_ptr(), buf_ptr, bytes.len());
            }
            bytes.len()
        } else {
            0
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_paste_text(ptr: *const u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let slice = unsafe { core::slice::from_raw_parts(ptr, len) };
    if let Ok(text) = core::str::from_utf8(slice) {
        with_vm(|vm| {
            if let Some(ref mut k) = vm.kernel {
                if k.active_vt == 3 && k.wayland_active {
                    if let Some(ref mut comp) = vm.compositor {
                        comp.paste_text(text, k);
                    }
                }
            }
        });
    }
}

#[no_mangle]
pub extern "C" fn vm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return core::ptr::null_mut();
    }
    let layout = Layout::from_size_align(len, 8).unwrap();
    unsafe { alloc(layout) }
}

#[no_mangle]
pub extern "C" fn vm_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let layout = Layout::from_size_align(len, 8).unwrap();
    unsafe { dealloc(ptr, layout) };
}

#[no_mangle]
pub extern "C" fn vm_get_telemetry(out_ptr: *mut u32) {
    if out_ptr.is_null() {
        return;
    }
    with_vm(|vm| {
        let tel = if let Some(ref k) = vm.kernel {
            let used = k
                .sysctl
                .get("vm.stats.used_kb")
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            Telemetry {
                state: vm.state as u32,
                pid_count: k.procs.count(),
                mem_used_kb: used,
                mem_total_kb: k.boot_info.phys_mem_kb,
                syscalls_total: k.syscalls_total as u32,
                compositor_active: u32::from(k.wayland_active && k.active_vt == 3),
                uptime_secs: k.uptime_secs() as u32,
                active_vt: k.active_vt as u32,
            }
        } else {
            Telemetry {
                state: vm.state as u32,
                mem_total_kb: 262_144,
                ..Default::default()
            }
        };
        unsafe {
            core::ptr::write(out_ptr as *mut Telemetry, tel);
        }
    });
}

#[no_mangle]
pub extern "C" fn vm_reboot(single_user: u32) {
    with_vm(|vm| {
        vm.reboot(single_user != 0);
        if single_user != 0 {
            let info = vm.bootloader.build_boot_info();
            vm.boot_kernel(info, vm.last_now_ms);
        }
    });
}

#[no_mangle]
pub extern "C" fn vm_switch_vt(vt_idx: u32) {
    with_vm(|vm| {
        if let Some(ref mut k) = vm.kernel {
            let _ = k.switch_vt(vt_idx as usize);
        }
    });
}

#[no_mangle]
pub extern "C" fn vm_snapshot_export() -> usize {
    with_vm(|vm| {
        if let Some(ref k) = vm.kernel {
            vm.snapshot_buf = k.vfs.export_snapshot();
            vm.snapshot_buf.len()
        } else {
            0
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_snapshot_ptr() -> *const u8 {
    with_vm(|vm| vm.snapshot_buf.as_ptr()).unwrap_or(core::ptr::null())
}

#[no_mangle]
pub extern "C" fn vm_snapshot_import(ptr: *const u8, len: usize) -> u32 {
    if ptr.is_null() || len == 0 {
        return 0;
    }
    let data = unsafe { core::slice::from_raw_parts(ptr, len) }.to_vec();
    with_vm(|vm| {
        if let Some(ref mut k) = vm.kernel {
            let ts = k.epoch_secs() * 1000;
            u32::from(k.vfs.import_snapshot(&data, ts).is_ok())
        } else {
            vm.pending_snapshot = Some(data);
            1
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn vm_upload_file(
    path_ptr: *const u8,
    path_len: usize,
    data_ptr: *const u8,
    data_len: usize,
) -> u32 {
    if path_ptr.is_null() || path_len == 0 || data_ptr.is_null() {
        return 0;
    }
    let path_slice = unsafe { core::slice::from_raw_parts(path_ptr, path_len) };
    let data_slice = unsafe { core::slice::from_raw_parts(data_ptr, data_len) };
    let Ok(path) = core::str::from_utf8(path_slice) else {
        return 0;
    };
    with_vm(|vm| {
        if let Some(ref mut k) = vm.kernel {
            let ts = k.epoch_secs() * 1000;
            if let Some(pos) = path.rfind('/') {
                let parent = if pos == 0 { "/" } else { &path[..pos] };
                let _ = k.vfs.mkdir_p(parent, 0o755, ts);
            }
            u32::from(k.vfs.write_file(path, data_slice, 0o644, ts).is_ok())
        } else {
            0
        }
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_vm_lifecycle_boot_shell_wayland_snapshot() {
        vm_init(1280, 800, 12345, 1_764_662_400_000.0);
        // Boot via Enter key
        vm_key_event(keycode::ENTER, 0, 0, 1);
        vm_tick(100.0);

        let mut tel = Telemetry::default();
        vm_get_telemetry(&mut tel as *mut Telemetry as *mut u32);
        assert_eq!(tel.state, VmState::Running as u32);
        assert_eq!(tel.compositor_active, 1);
        assert_eq!(tel.active_vt, 3);

        // Type command into focused thz-term
        for ch in "echo wasm_ok > /home/root/wasm_test.txt".chars() {
            vm_key_event(ch as u32, ch as u32, 0, 1);
        }
        vm_key_event(keycode::ENTER, 0, 0, 1);
        vm_tick(200.0);

        // Export snapshot
        let len = vm_snapshot_export();
        assert!(len > 8);
        let ptr = vm_snapshot_ptr();
        let bytes = unsafe { core::slice::from_raw_parts(ptr, len) }.to_vec();

        // Reboot & re-import snapshot
        vm_reboot(0);
        assert_eq!(vm_snapshot_import(bytes.as_ptr(), bytes.len()), 1);
        vm_key_event(keycode::ENTER, 0, 0, 1);
        vm_tick(300.0);

        with_vm(|vm| {
            let k = vm.kernel.as_ref().unwrap();
            let content = k.vfs.read_file("/home/root/wasm_test.txt").unwrap();
            assert_eq!(content, b"wasm_ok\n");
        });
    }
}
