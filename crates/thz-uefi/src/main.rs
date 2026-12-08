#![no_std]
#![no_main]

extern crate alloc;

mod alloc_uefi;
mod ps2;
mod serial;
mod uefi;

use alloc::string::String;
use alloc::vec;
use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;

use thz_abi::{keycode, MouseEvent};
use thz_boot::{BootDecision, Bootloader};
use thz_kernel::fb::Framebuffer;
use thz_kernel::keymap::{KbdLayout, Ps2Decoder};
use thz_kernel::Kernel;
use thz_userland::{run_init, ShellAction, ShellSession};
use thz_wayland::{ClientAction, WaylandCompositor};

use crate::ps2::{Ps2Event, Ps2State};
use crate::uefi::{
    BootServices, EfiTime, GraphicsOutputProtocol, Handle, SystemTable, EFI_SUCCESS, GOP_GUID,
};

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial::write_str("\n[PANIC] THZ-BSD UEFI kernel panic: ");
    if let Some(loc) = info.location() {
        serial::write_str(loc.file());
    }
    serial::write_str("\n");
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[inline]
fn rdtsc() -> u64 {
    0
}

static UEFI_BOOT_TSC: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static UEFI_TICKS_PER_MS_X1000: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(100_000_000);

fn uefi_now_ms() -> f64 {
    let boot = UEFI_BOOT_TSC.load(core::sync::atomic::Ordering::Relaxed);
    let tpm = (UEFI_TICKS_PER_MS_X1000.load(core::sync::atomic::Ordering::Relaxed) as f64) / 1000.0;
    (rdtsc().saturating_sub(boot)) as f64 / tpm.max(1.0)
}

#[inline]
fn cpu_pause() {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    unsafe {
        core::arch::asm!("pause", options(nomem, nostack));
    }
}

unsafe fn blit_to_gop(
    fb: &Framebuffer,
    vram_base: *mut u32,
    prev_vram: &mut [u32],
    gop_w: u32,
    gop_h: u32,
    stride: u32,
    is_bgrx: bool,
) {
    let copy_w = fb.width.min(gop_w) as usize;
    let copy_h = fb.height.min(gop_h) as usize;
    let fb_w = fb.width as usize;

    for y in 0..copy_h {
        let dst_row = vram_base.add(y * stride as usize);
        let src_row = fb.data.as_ptr().add(y * fb_w * 4);
        let prev_row = &mut prev_vram[y * copy_w..(y + 1) * copy_w];
        for x in 0..copy_w {
            let s = src_row.add(x * 4);
            let r = *s;
            let g = *s.add(1);
            let b = *s.add(2);
            let px = if is_bgrx {
                ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
            } else {
                ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
            };
            if prev_row[x] != px {
                prev_row[x] = px;
                dst_row.add(x).write_volatile(px);
            }
        }
    }
}

unsafe fn exit_boot_services(image_handle: Handle, bs: *mut BootServices) {
    let mut mmap_buf = vec![0u8; 32768];
    for _ in 0..4 {
        let mut mmap_size = mmap_buf.len();
        let mut map_key = 0usize;
        let mut desc_size = 0usize;
        let mut desc_ver = 0u32;
        let st = ((*bs).get_memory_map)(
            &mut mmap_size,
            mmap_buf.as_mut_ptr(),
            &mut map_key,
            &mut desc_size,
            &mut desc_ver,
        );
        if st == EFI_SUCCESS {
            if ((*bs).exit_boot_services)(image_handle, map_key) == EFI_SUCCESS {
                return;
            }
        } else if mmap_size > mmap_buf.len() {
            mmap_buf.resize(mmap_size + 4096, 0);
        }
    }
}

#[no_mangle]
pub extern "efiapi" fn efi_main(image_handle: Handle, st: *mut SystemTable) -> usize {
    serial::write_str("\n[UEFI] THZ-BSD 1.0-RELEASE (amd64) starting efi_main...\n");

    let bs = unsafe { (*st).boot_services };
    let rs = unsafe { (*st).runtime_services };

    if !alloc_uefi::init(bs) {
        serial::write_str("[UEFI] ERROR: AllocatePages 32MB heap failed\n");
        loop {
            unsafe { core::arch::asm!("hlt") };
        }
    }

    unsafe {
        let _ = ((*bs).set_watchdog_timer)(0, 0, 0, ptr::null());
    }

    // Locate GOP framebuffer
    let mut gop_ptr: *mut c_void = ptr::null_mut();
    let status = unsafe { ((*bs).locate_protocol)(&GOP_GUID, ptr::null_mut(), &mut gop_ptr) };
    if status != EFI_SUCCESS || gop_ptr.is_null() {
        serial::write_str("[UEFI] ERROR: GraphicsOutputProtocol not found\n");
        loop {
            unsafe { core::arch::asm!("hlt") };
        }
    }

    let gop = gop_ptr as *mut GraphicsOutputProtocol;
    let mode = unsafe { (*gop).mode };
    let info = unsafe { (*mode).info };
    let fb_w = unsafe { (*info).horizontal_resolution };
    let fb_h = unsafe { (*info).vertical_resolution };
    let stride = unsafe { (*info).pixels_per_scan_line };
    let is_bgrx = unsafe { (*info).pixel_format == 1 };
    let vram = unsafe { (*mode).frame_buffer_base as *mut u32 };

    serial::write_str("[UEFI] GOP framebuffer initialized\n");

    // Read RTC epoch
    let mut efi_time = EfiTime::default();
    unsafe {
        let _ = ((*rs).get_time)(&mut efi_time, ptr::null_mut());
    }
    let epoch_ms = 1_764_662_400_000u64 + (efi_time.second as u64) * 1000;

    // Calibrate RDTSC ticks per millisecond using UEFI Stall(10ms)
    let t0 = rdtsc();
    unsafe {
        let _ = ((*bs).stall)(10_000);
    }
    let t1 = rdtsc();
    let ticks_per_ms = ((t1.saturating_sub(t0)) as f64 / 10.0).max(100_000.0);

    // Hand off hardware from UEFI firmware to THZ-BSD bare-metal drivers
    unsafe {
        exit_boot_services(image_handle, bs);
    }
    ps2::init_ps2();
    serial::write_str("[UEFI] ExitBootServices OK -> i8042 PS/2 ABNT2 active\n");

    let boot_tsc = rdtsc();
    UEFI_BOOT_TSC.store(boot_tsc, core::sync::atomic::Ordering::Relaxed);
    UEFI_TICKS_PER_MS_X1000.store((ticks_per_ms * 1000.0) as u64, core::sync::atomic::Ordering::Relaxed);
    let mut boot_fb = Framebuffer::new(fb_w, fb_h);
    let mut bootloader = Bootloader::new(fb_w, fb_h, 0x5448_5A42_5344_0001, epoch_ms, 0.0);
    let mut kernel_opt: Option<Kernel> = None;
    let mut comp_opt: Option<WaylandCompositor> = None;
    let mut vt_shells = [ShellSession::new(), ShellSession::new()];
    let mut vt_inputs = [String::new(), String::new()];
    let mut mouse_x = (fb_w / 2) as i32;
    let mut mouse_y = (fb_h / 2) as i32;
    let mut ps2_state = Ps2State::new();
    let mut kbd_decoder = Ps2Decoder::new(KbdLayout::BrAbnt2);
    let mut prev_vram = vec![0xFFFF_FFFFu32; (fb_w as usize) * (fb_h as usize)];
    let mut last_render_ms = -1000.0f64;

    loop {
        let now_ms = (rdtsc().saturating_sub(boot_tsc)) as f64 / ticks_per_ms;
        let mut had_input = false;

        if let Some(ref k) = kernel_opt {
            if let Ok(bytes) = k.vfs.read_file("/etc/kbdmap.conf") {
                if let Ok(s) = core::str::from_utf8(&bytes) {
                    if let Some(l) = KbdLayout::from_str(s) {
                        kbd_decoder.layout = l;
                    }
                }
            }
        }

        // 1. Poll bare-metal i8042 PS/2 keyboard & mouse
        while let Some(ev) = ps2::poll_one(&mut ps2_state, &mut kbd_decoder) {
            had_input = true;
            match ev {
                Ps2Event::Key(kev) => {
                    if let Some(ref mut k) = kernel_opt {
                        match kev.keycode {
                            keycode::F1 => {
                                let _ = k.switch_vt(0);
                            }
                            keycode::F2 => {
                                let _ = k.switch_vt(1);
                            }
                            keycode::F3 => {
                                let _ = k.switch_vt(2);
                            }
                            keycode::F4 => {
                                let _ = k.switch_vt(3);
                            }
                            _ => {
                                if k.active_vt == 3 && k.wayland_active {
                                    if let Some(ref mut comp) = comp_opt {
                                        comp.handle_key(kev, k);
                                    }
                                } else if k.active_vt < 2 {
                                    let vt_idx = k.active_vt;
                                    match kev.keycode {
                                        keycode::ENTER => {
                                            let line = vt_inputs[vt_idx].clone();
                                            vt_inputs[vt_idx].clear();
                                            k.vts[vt_idx].write_char('\n');
                                            let res = vt_shells[vt_idx].execute_line(&line, k);
                                            if !res.output.is_empty() {
                                                k.vts[vt_idx].write_str(&res.output);
                                                if !res.output.ends_with('\n') {
                                                    k.vts[vt_idx].write_char('\n');
                                                }
                                            }
                                            match res.action {
                                                Some(ShellAction::StartWayland) | Some(ShellAction::LaunchApp(_)) => {
                                                    if comp_opt.is_none() {
                                                        comp_opt = Some(WaylandCompositor::new(k));
                                                    }
                                                    k.wayland_active = true;
                                                    k.active_vt = 3;
                                                    last_render_ms = -1000.0;
                                                }
                                                Some(ShellAction::Reboot) | Some(ShellAction::Halt) => {
                                                    unsafe { ((*rs).reset_system)(0, EFI_SUCCESS, 0, ptr::null()) };
                                                }
                                                None => {}
                                            }
                                            let p = vt_shells[vt_idx].prompt();
                                            k.vts[vt_idx].write_str(&p);
                                        }
                                        keycode::BACKSPACE => {
                                            if vt_inputs[vt_idx].pop().is_some() {
                                                k.vts[vt_idx].write_str("\x08 \x08");
                                            }
                                        }
                                        _ => {
                                            if let Some(c) = kev.ch {
                                                vt_inputs[vt_idx].push(c);
                                                k.vts[vt_idx].write_char(c);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        bootloader.handle_key(kev);
                    }
                }
                Ps2Event::Mouse { dx, dy, buttons } => {
                    mouse_x = (mouse_x + dx).clamp(0, fb_w as i32 - 1);
                    mouse_y = (mouse_y + dy).clamp(0, fb_h as i32 - 1);
                    if let (Some(ref mut k), Some(ref mut comp)) = (&mut kernel_opt, &mut comp_opt) {
                        if k.active_vt == 3 && k.wayland_active {
                            comp.handle_mouse(
                                MouseEvent {
                                    x: mouse_x,
                                    y: mouse_y,
                                    buttons,
                                    wheel_y: 0,
                                },
                                k,
                            );
                        }
                    }
                }
            }
        }

        // 2. Tick & Render
        let should_render = had_input || (now_ms - last_render_ms >= 50.0);
        if let Some(ref mut k) = kernel_opt {
            k.tick(now_ms);
            if should_render {
                last_render_ms = now_ms;
                if k.active_vt == 3 && k.wayland_active {
                    if let Some(ref mut comp) = comp_opt {
                        comp.render(k, now_ms);
                        if let Some(act) = comp.pending_action.take() {
                            match act {
                                ClientAction::SwitchVt(vt) => {
                                    let _ = k.switch_vt(vt);
                                }
                                ClientAction::Reboot | ClientAction::Halt => {
                                    unsafe { ((*rs).reset_system)(0, EFI_SUCCESS, 0, ptr::null()) };
                                }
                                _ => {}
                            }
                        }
                    }
                } else {
                    k.render_active_vt();
                }

                unsafe {
                    blit_to_gop(&k.fb, vram, &mut prev_vram, fb_w, fb_h, stride, is_bgrx);
                }
                k.fb.dirty = false;
            }

            let bytes = k.read_serial(1024);
            for b in bytes {
                serial::write_byte(b);
            }
        } else {
            match bootloader.tick(now_ms) {
                BootDecision::Pending => {
                    if bootloader.dirty {
                        bootloader.render(&mut boot_fb);
                        unsafe {
                            blit_to_gop(&boot_fb, vram, &mut prev_vram, fb_w, fb_h, stride, is_bgrx);
                        }
                        boot_fb.dirty = false;
                    }
                }
                BootDecision::Boot(mut info) => {
                    info.fb_width = fb_w;
                    info.fb_height = fb_h;
                    info.arch = String::from("amd64");
                    info.platform = String::from("UEFI-BareMetal");
                    let mut k = Kernel::boot(info.clone(), now_ms);
                    k.clock_fn = Some(uefi_now_ms);
                    run_init(&mut k);
                    for i in 0..2 {
                        let p = vt_shells[i].prompt();
                        k.vts[i].write_str(&p);
                    }
                    let comp = if !info.single_user {
                        Some(WaylandCompositor::new(&mut k))
                    } else {
                        None
                    };
                    let bytes = k.read_serial(4096);
                    for b in bytes {
                        serial::write_byte(b);
                    }
                    kernel_opt = Some(k);
                    comp_opt = comp;
                }
                BootDecision::Reboot => {
                    unsafe { ((*rs).reset_system)(0, EFI_SUCCESS, 0, ptr::null()) };
                }
            }
        }

        cpu_pause();
    }
}
