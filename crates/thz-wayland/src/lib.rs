#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod clients;
pub mod compositor;
pub mod protocol;

pub use clients::ClientAction;
pub use compositor::WaylandCompositor;

#[cfg(test)]
mod tests {
    use super::*;
    use thz_abi::{keycode, BootInfo, KeyEvent};
    use thz_kernel::Kernel;

    #[test]
    fn compositor_renders_and_handles_terminal_input() {
        let mut k = Kernel::boot(BootInfo::default(), 1000.0);
        let mut comp = WaylandCompositor::new(&mut k);
        assert_eq!(comp.windows.len(), 2);

        // Focus is on thz-term (or switch to it)
        comp.handle_mouse(
            thz_abi::MouseEvent {
                x: 100,
                y: 120,
                buttons: thz_abi::mouse_btn::LEFT,
                wheel_y: 0,
            },
            &mut k,
        );
        comp.handle_mouse(
            thz_abi::MouseEvent {
                x: 100,
                y: 120,
                buttons: 0,
                wheel_y: 0,
            },
            &mut k,
        );

        for ch in "uname -s".chars() {
            comp.handle_key(
                KeyEvent {
                    keycode: ch as u32,
                    ch: Some(ch),
                    modifiers: 0,
                    pressed: true,
                },
                &mut k,
            );
        }
        comp.handle_key(
            KeyEvent {
                keycode: keycode::ENTER,
                ch: None,
                modifiers: 0,
                pressed: true,
            },
            &mut k,
        );
        comp.render(&mut k, 1100.0);
        assert!(k.fb.dirty);
    }
}
