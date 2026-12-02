//! UEFI `SimpleTextInputProtocol` translation with `br-abnt2` and `us` keymaps.

use thz_abi::{key_mod, keycode, KeyEvent};

use crate::uefi::InputKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbdLayout {
    BrAbnt2,
    Us,
}

impl KbdLayout {
    pub fn from_str(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("us") {
            Some(Self::Us)
        } else if trimmed.eq_ignore_ascii_case("br-abnt2") || trimmed.eq_ignore_ascii_case("abnt2") {
            Some(Self::BrAbnt2)
        } else {
            None
        }
    }
}

pub fn translate_uefi_key(k: InputKey, layout: KbdLayout) -> Option<KeyEvent> {
    if k.scan_code != 0 {
        let kc = match k.scan_code {
            0x01 => keycode::UP,
            0x02 => keycode::DOWN,
            0x03 => keycode::RIGHT,
            0x04 => keycode::LEFT,
            0x05 => keycode::HOME,
            0x06 => keycode::END,
            0x09 => keycode::PAGE_UP,
            0x0A => keycode::PAGE_DOWN,
            0x0B => keycode::F1,
            0x0C => keycode::F2,
            0x0D => keycode::F3,
            0x0E => keycode::F4,
            0x17 => keycode::ESC,
            _ => 0,
        };
        if kc != 0 {
            return Some(KeyEvent {
                keycode: kc,
                ch: None,
                modifiers: 0,
                pressed: true,
            });
        }
    }

    if k.unicode_char == 0 {
        return None;
    }

    match k.unicode_char {
        0x000A => None, // Ignore stray LF paired with CR
        0x000D => Some(KeyEvent {
            keycode: keycode::ENTER,
            ch: None,
            modifiers: 0,
            pressed: true,
        }),
        0x0008 | 0x007F => Some(KeyEvent {
            keycode: keycode::BACKSPACE,
            ch: None,
            modifiers: 0,
            pressed: true,
        }),
        0x0009 => Some(KeyEvent {
            keycode: keycode::TAB,
            ch: Some('\t'),
            modifiers: 0,
            pressed: true,
        }),
        0x001B => Some(KeyEvent {
            keycode: keycode::ESC,
            ch: None,
            modifiers: 0,
            pressed: true,
        }),
        // Ctrl+C, Ctrl+L, Ctrl+S
        0x0003 => Some(KeyEvent {
            keycode: b'C' as u32,
            ch: Some('c'),
            modifiers: key_mod::CTRL,
            pressed: true,
        }),
        0x000C => Some(KeyEvent {
            keycode: b'L' as u32,
            ch: Some('l'),
            modifiers: key_mod::CTRL,
            pressed: true,
        }),
        0x0013 => Some(KeyEvent {
            keycode: b'S' as u32,
            ch: Some('s'),
            modifiers: key_mod::CTRL,
            pressed: true,
        }),
        raw => {
            let mut c = char::from_u32(raw as u32)?;
            if layout == KbdLayout::BrAbnt2 {
                c = remap_us_to_abnt2(c);
            }
            Some(KeyEvent {
                keycode: c as u32,
                ch: Some(c),
                modifiers: 0,
                pressed: true,
            })
        }
    }
}

fn remap_us_to_abnt2(c: char) -> char {
    match c {
        ';' => 'ç',
        ':' => 'Ç',
        '/' => ';',
        '?' => ':',
        '`' => '\'',
        '~' => '"',
        '\'' => '~',
        '"' => '^',
        '[' => '´',
        '{' => '`',
        ']' => '[',
        '}' => '{',
        '\\' => ']',
        '|' => '}',
        _ => c,
    }
}
