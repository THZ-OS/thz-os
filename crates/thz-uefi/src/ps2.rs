//! Bare-metal i8042 PS/2 keyboard (`0x60`/`0x64`) and 3-byte mouse driver.

use thz_abi::{mouse_btn, KeyEvent};
use thz_kernel::keymap::Ps2Decoder;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use core::arch::asm;

const DATA_PORT: u16 = 0x60;
const STATUS_PORT: u16 = 0x64;
const CMD_PORT: u16 = 0x64;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
unsafe fn outb(port: u16, val: u8) {
    asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[inline]
unsafe fn inb(_port: u16) -> u8 {
    0
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[inline]
unsafe fn outb(_port: u16, _val: u8) {}

fn wait_write() {
    for _ in 0..100_000 {
        if unsafe { inb(STATUS_PORT) & 0x02 } == 0 {
            return;
        }
    }
}

fn wait_read() -> bool {
    for _ in 0..100_000 {
        if unsafe { inb(STATUS_PORT) & 0x01 } != 0 {
            return true;
        }
    }
    false
}

fn send_cmd(cmd: u8) {
    wait_write();
    unsafe { outb(CMD_PORT, cmd) };
}

fn send_data(val: u8) {
    wait_write();
    unsafe { outb(DATA_PORT, val) };
}

fn drain_buffer() {
    for _ in 0..256 {
        if unsafe { inb(STATUS_PORT) & 0x01 } == 0 {
            break;
        }
        unsafe {
            let _ = inb(DATA_PORT);
        }
    }
}

pub struct Ps2State {
    mouse_pkt: [u8; 3],
    mouse_idx: usize,
}

impl Ps2State {
    pub const fn new() -> Self {
        Self {
            mouse_pkt: [0; 3],
            mouse_idx: 0,
        }
    }
}

pub fn init_ps2() {
    drain_buffer();
    // Enable keyboard (port 1) & auxiliary mouse (port 2)
    send_cmd(0xAE);
    send_cmd(0xA8);

    // Read controller configuration byte, disable IRQs (polling mode), enable translation
    send_cmd(0x20);
    if wait_read() {
        let mut cfg = unsafe { inb(DATA_PORT) };
        cfg &= !0x03; // Disable IRQ1 & IRQ12
        cfg |= 0x40;  // Keep Set-1 translation enabled
        cfg &= !0x30; // Enable both clocks
        send_cmd(0x60);
        send_data(cfg);
    }

    // Enable PS/2 mouse data reporting (0xD4 -> 0xF4)
    send_cmd(0xD4);
    send_data(0xF4);
    drain_buffer();
}

pub enum Ps2Event {
    Key(KeyEvent),
    Mouse { dx: i32, dy: i32, buttons: u32 },
}

pub fn poll_one(state: &mut Ps2State, dec: &mut Ps2Decoder) -> Option<Ps2Event> {
    let status = unsafe { inb(STATUS_PORT) };
    if (status & 0x01) == 0 {
        return None;
    }
    let byte = unsafe { inb(DATA_PORT) };
    if (status & 0x20) != 0 {
        // Mouse byte
        if state.mouse_idx == 0 && (byte & 0x08) == 0 {
            return None; // Sync bit missing
        }
        state.mouse_pkt[state.mouse_idx] = byte;
        state.mouse_idx += 1;
        if state.mouse_idx == 3 {
            state.mouse_idx = 0;
            let b0 = state.mouse_pkt[0];
            let dx = (state.mouse_pkt[1] as i8) as i32;
            let dy = -((state.mouse_pkt[2] as i8) as i32);
            let mut btns = 0u32;
            if (b0 & 0x01) != 0 {
                btns |= mouse_btn::LEFT;
            }
            if (b0 & 0x02) != 0 {
                btns |= mouse_btn::RIGHT;
            }
            if (b0 & 0x04) != 0 {
                btns |= mouse_btn::MIDDLE;
            }
            return Some(Ps2Event::Mouse { dx, dy, buttons: btns });
        }
        None
    } else {
        // Keyboard Set-1 scancode
        dec.feed(byte).map(Ps2Event::Key)
    }
}
