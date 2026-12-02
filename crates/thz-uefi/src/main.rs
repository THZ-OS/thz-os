#![no_std]
#![no_main]

extern crate alloc;

mod alloc_uefi;
mod keymap;
mod serial;
mod uefi;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;

use thz_abi::{keycode, mouse_btn, MouseEvent};
use thz_boot::{BootDecision, Bootloader};
use thz_kernel::fb::Framebuffer;
use thz_kernel::Kernel;
use thz_userland::{run_init, ShellAction, ShellSession};
use thz_wayland::{ClientAction, WaylandCompositor};

use crate::keymap::{translate_uefi_key, KbdLayout};
use crate::uefi::{
    EfiTime, GraphicsOutputProtocol, Handle, InputKey, SimplePointerProtocol, SimplePointerState,
    SystemTable, EFI_SUCCESS, GOP_GUID, SIMPLE_POINTER_GUID,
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

#[no_mangle]
pub extern "efiapi" fn efi_main(_image_handle: Handle, st: *mut SystemTable) -> usize {
    serial::write_str("\n[UEFI] THZ-BSD 1.0-RELEASE (amd64) starting efi_main...\n");

    let bs = unsafe { (*st).boot_services };
    let rs = unsafe { (*st).runtime_services };
    alloc_uefi::init(bs);

    // Disable 5-minute UEFI watchdog timer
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

    // Optional mouse pointer
    let mut mouse_ptr: *mut c_void = ptr::null_mut();
    let mouse_ok = unsafe {
        ((*bs).locate_protocol)(&SIMPLE_POINTER_GUID, ptr::null_mut(), &mut mouse_ptr) == EFI_SUCCESS
            && !mouse_ptr.is_null()
    };
    let pointer = if mouse_ok {
        Some(mouse_ptr as *mut SimplePointerProtocol)
    } else {
        None
    };

    // Read RTC epoch
    let mut efi_time = EfiTime::default();
    unsafe {
        let _ = ((*rs).get_time)(&mut efi_time, ptr::null_mut());
    }
    let epoch_ms = 1_764_662_400_000u64 + (efi_time.second as u64) * 1000;

    let mut now_ms = 0.0f64;
    let mut boot_fb = Framebuffer::new(fb_w, fb_h);
    let mut bootloader = Bootloader::new(fb_w, fb_h, 0x5448_5A42_5344_0001, epoch_ms, 0.0);
    let mut kernel_opt: Option<Kernel> = None;
    let mut comp_opt: Option<WaylandCompositor> = None;
    let mut vt_shells = [ShellSession::new(), ShellSession::new()];
    let mut vt_inputs = [String::new(), String::new()];
    let mut mouse_x = (fb_w / 2) as i32;
    let mut mouse_y = (fb_h / 2) as i32;
    let mut kbd_layout = KbdLayout::BrAbnt2;
    let mut prev_vram = vec![0xFFFF_FFFFu32; (fb_w as usize) * (fb_h as usize)];
    let mut last_render_ms = -1000.0f64;

    loop {
        let mut had_input = false;
        if let Some(ref k) = kernel_opt {
            if let Ok(bytes) = k.vfs.read_file("/etc/kbdmap.conf") {
                if let Ok(s) = core::str::from_utf8(&bytes) {
                    if let Some(l) = KbdLayout::from_str(s) {
                        kbd_layout = l;
                    }
                }
            }
        }

        // 1. Pump & Poll UEFI keyboard
        let con_in = unsafe { (*st).con_in };
        unsafe {
            let _ = ((*bs).check_event)((*con_in).wait_for_key);
        }
        let mut key = InputKey::default();
        while unsafe { ((*con_in).read_key_stroke)(con_in, &mut key) == EFI_SUCCESS } {
            had_input = true;
            if let Some(ev) = translate_uefi_key(key, kbd_layout) {
                if let Some(ref mut k) = kernel_opt {
                    match ev.keycode {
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
                                    comp.handle_key(ev, k);
                                }
                            } else if k.active_vt < 2 {
                                let vt_idx = k.active_vt;
                                match ev.keycode {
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
                                            Some(ShellAction::StartWayland) => {
                                                if comp_opt.is_none() {
                                                    comp_opt = Some(WaylandCompositor::new(k));
                                                }
                                                k.wayland_active = true;
                                                k.active_vt = 3;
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
                                        if let Some(c) = ev.ch {
                                            vt_inputs[vt_idx].push(c);
                                            k.vts[vt_idx].write_char(c);
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    bootloader.handle_key(ev);
                }
            }
        }

        // 2. Poll UEFI pointer
        if let Some(p_proto) = pointer {
            let mut pstate = SimplePointerState::default();
            if unsafe { ((*p_proto).get_state)(p_proto, &mut pstate) == EFI_SUCCESS } {
                had_input = true;
                let (res_x, res_y) = unsafe {
                    let m = (*p_proto).mode;
                    if !m.is_null() {
                        ((*m).resolution_x as i32, (*m).resolution_y as i32)
                    } else {
                        (0, 0)
                    }
                };
                let dx = if res_x > 1 {
                    (pstate.relative_movement_x * 6) / res_x
                } else {
                    pstate.relative_movement_x
                };
                let dy = if res_y > 1 {
                    (pstate.relative_movement_y * 6) / res_y
                } else {
                    pstate.relative_movement_y
                };
                mouse_x = (mouse_x + dx).clamp(0, fb_w as i32 - 1);
                mouse_y = (mouse_y + dy).clamp(0, fb_h as i32 - 1);
                let mut btns = 0u32;
                if pstate.left_button != 0 {
                    btns |= mouse_btn::LEFT;
                }
                if pstate.right_button != 0 {
                    btns |= mouse_btn::RIGHT;
                }
                if let (Some(ref mut k), Some(ref mut comp)) = (&mut kernel_opt, &mut comp_opt) {
                    if k.active_vt == 3 && k.wayland_active {
                        comp.handle_mouse(
                            MouseEvent {
                                x: mouse_x,
                                y: mouse_y,
                                buttons: btns,
                                wheel_y: 0,
                            },
                            k,
                        );
                    }
                }
            }
        }

        // 3. Tick & Render (throttled when idle for ultra-responsive keyboard polling)
        let should_render = had_input || (now_ms - last_render_ms >= 100.0);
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

            // Flush kernel serial ring to COM1 (0x3F8)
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

        // ~200 Hz responsive polling (5ms stall)
        unsafe {
            let _ = ((*bs).stall)(5_000);
        }
        now_ms += 5.0;
    }
}
