//! Direct x86/x86_64 `COM1` (0x3F8) 16550 UART serial output (no-op fallback on non-x86).

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use core::arch::asm;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
const COM1: u16 = 0x3F8;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
unsafe fn outb(port: u16, val: u8) {
    asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack, preserves_flags));
    val
}

#[allow(dead_code)]
pub fn init_com1() {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    unsafe {
        outb(COM1 + 1, 0x00); // Disable interrupts
        outb(COM1 + 3, 0x80); // Enable DLAB
        outb(COM1 + 0, 0x01); // 115200 baud (divisor 1)
        outb(COM1 + 1, 0x00);
        outb(COM1 + 3, 0x03); // 8N1
        outb(COM1 + 2, 0xC7); // Enable FIFO
        outb(COM1 + 4, 0x0B); // IRQs enabled, RTS/DSR set
    }
}

pub fn write_byte(b: u8) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    unsafe {
        for _ in 0..10_000 {
            if (inb(COM1 + 5) & 0x20) != 0 {
                break;
            }
        }
        outb(COM1, b);
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let _ = b;
}

pub fn write_str(s: &str) {
    for &b in s.as_bytes() {
        if b == b'\n' {
            write_byte(b'\r');
        }
        write_byte(b);
    }
}
