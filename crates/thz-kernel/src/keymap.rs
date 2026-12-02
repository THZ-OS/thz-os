//! Full 107-key PS/2 Set-1 Scancode Decoder with native `pt-br` ABNT2 (default)
//! and `us` (US-101) layouts, dead-key composition, and extended `0xE0` handling.

use thz_abi::{key_mod, keycode, KeyEvent};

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
        } else if trimmed.eq_ignore_ascii_case("br-abnt2")
            || trimmed.eq_ignore_ascii_case("abnt2")
            || trimmed.eq_ignore_ascii_case("pt-br")
        {
            Some(Self::BrAbnt2)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadKey {
    Acute,
    Grave,
    Tilde,
    Circumflex,
}

impl DeadKey {
    fn as_char(self) -> char {
        match self {
            Self::Acute => '´',
            Self::Grave => '`',
            Self::Tilde => '~',
            Self::Circumflex => '^',
        }
    }

    fn compose(self, base: char) -> Option<char> {
        match (self, base) {
            (Self::Acute, 'a') => Some('á'),
            (Self::Acute, 'e') => Some('é'),
            (Self::Acute, 'i') => Some('í'),
            (Self::Acute, 'o') => Some('ó'),
            (Self::Acute, 'u') => Some('ú'),
            (Self::Grave, 'a') => Some('à'),
            (Self::Tilde, 'a') => Some('ã'),
            (Self::Tilde, 'o') => Some('õ'),
            (Self::Circumflex, 'a') => Some('â'),
            (Self::Circumflex, 'e') => Some('ê'),
            (Self::Circumflex, 'o') => Some('ô'),
            _ => None,
        }
    }
}

pub struct Ps2Decoder {
    pub layout: KbdLayout,
    pub lshift: bool,
    pub rshift: bool,
    pub lctrl: bool,
    pub rctrl: bool,
    pub lalt: bool,
    pub altgr: bool,
    pub caps_lock: bool,
    pub e0_prefix: bool,
    pub dead_key: Option<DeadKey>,
}

impl Ps2Decoder {
    pub const fn new(layout: KbdLayout) -> Self {
        Self {
            layout,
            lshift: false,
            rshift: false,
            lctrl: false,
            rctrl: false,
            lalt: false,
            altgr: false,
            caps_lock: false,
            e0_prefix: false,
            dead_key: None,
        }
    }

    fn shift(&self) -> bool {
        self.lshift || self.rshift
    }

    fn ctrl(&self) -> bool {
        self.lctrl || self.rctrl
    }

    fn modifiers(&self) -> u32 {
        let mut m = 0u32;
        if self.shift() {
            m |= key_mod::SHIFT;
        }
        if self.ctrl() {
            m |= key_mod::CTRL;
        }
        if self.lalt || self.altgr {
            m |= key_mod::ALT;
        }
        m
    }

    /// Feeds one raw PS/2 Set-1 scancode byte and returns `Some(KeyEvent)` on key press.
    pub fn feed(&mut self, sc: u8) -> Option<KeyEvent> {
        if sc == 0xE0 {
            self.e0_prefix = true;
            return None;
        }
        if sc == 0xE1 {
            return None;
        }

        let released = (sc & 0x80) != 0;
        let make = sc & 0x7F;
        let is_e0 = self.e0_prefix;
        self.e0_prefix = false;

        if is_e0 {
            match make {
                0x1D => {
                    self.rctrl = !released;
                    return None;
                }
                0x38 => {
                    self.altgr = !released;
                    return None;
                }
                _ => {}
            }
            if released {
                return None;
            }
            let mods = self.modifiers();
            return match make {
                0x1C => Some(KeyEvent {
                    keycode: keycode::ENTER,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x35 => Some(KeyEvent {
                    keycode: b'/' as u32,
                    ch: Some('/'),
                    modifiers: mods,
                    pressed: true,
                }),
                0x47 => Some(KeyEvent {
                    keycode: keycode::HOME,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x48 => Some(KeyEvent {
                    keycode: keycode::UP,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x49 => Some(KeyEvent {
                    keycode: keycode::PAGE_UP,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x4B => Some(KeyEvent {
                    keycode: keycode::LEFT,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x4D => Some(KeyEvent {
                    keycode: keycode::RIGHT,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x4F => Some(KeyEvent {
                    keycode: keycode::END,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x50 => Some(KeyEvent {
                    keycode: keycode::DOWN,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x51 => Some(KeyEvent {
                    keycode: keycode::PAGE_DOWN,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                0x53 => Some(KeyEvent {
                    keycode: keycode::DELETE,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                }),
                _ => None,
            };
        }

        // Non-E0 modifier keys
        match make {
            0x2A => {
                self.lshift = !released;
                return None;
            }
            0x36 => {
                self.rshift = !released;
                return None;
            }
            0x1D => {
                self.lctrl = !released;
                return None;
            }
            0x38 => {
                self.lalt = !released;
                return None;
            }
            0x3A => {
                if !released {
                    self.caps_lock = !self.caps_lock;
                }
                return None;
            }
            _ => {}
        }

        if released {
            return None;
        }

        let mods = self.modifiers();
        match make {
            0x01 => {
                self.dead_key = None;
                return Some(KeyEvent {
                    keycode: keycode::ESC,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                });
            }
            0x0E => {
                self.dead_key = None;
                return Some(KeyEvent {
                    keycode: keycode::BACKSPACE,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                });
            }
            0x0F => {
                self.dead_key = None;
                return Some(KeyEvent {
                    keycode: keycode::TAB,
                    ch: Some('\t'),
                    modifiers: mods,
                    pressed: true,
                });
            }
            0x1C => {
                self.dead_key = None;
                return Some(KeyEvent {
                    keycode: keycode::ENTER,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                });
            }
            0x3B => {
                return Some(KeyEvent {
                    keycode: keycode::F1,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                })
            }
            0x3C => {
                return Some(KeyEvent {
                    keycode: keycode::F2,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                })
            }
            0x3D => {
                return Some(KeyEvent {
                    keycode: keycode::F3,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                })
            }
            0x3E => {
                return Some(KeyEvent {
                    keycode: keycode::F4,
                    ch: None,
                    modifiers: mods,
                    pressed: true,
                })
            }
            _ => {}
        }

        let shift = self.shift();
        let upper_alpha = shift ^ self.caps_lock;

        // Dead keys in ABNT2
        if self.layout == KbdLayout::BrAbnt2 && !self.ctrl() && !self.altgr {
            match make {
                0x1A => {
                    let dk = if shift { DeadKey::Grave } else { DeadKey::Acute };
                    if self.dead_key == Some(dk) {
                        self.dead_key = None;
                        let c = dk.as_char();
                        return Some(KeyEvent {
                            keycode: c as u32,
                            ch: Some(c),
                            modifiers: mods,
                            pressed: true,
                        });
                    }
                    self.dead_key = Some(dk);
                    return None;
                }
                0x28 => {
                    let dk = if shift {
                        DeadKey::Circumflex
                    } else {
                        DeadKey::Tilde
                    };
                    if self.dead_key == Some(dk) {
                        self.dead_key = None;
                        let c = dk.as_char();
                        return Some(KeyEvent {
                            keycode: c as u32,
                            ch: Some(c),
                            modifiers: mods,
                            pressed: true,
                        });
                    }
                    self.dead_key = Some(dk);
                    return None;
                }
                _ => {}
            }
        }

        let ch_opt = match self.layout {
            KbdLayout::BrAbnt2 => self.map_abnt2(make, shift, upper_alpha),
            KbdLayout::Us => self.map_us(make, shift, upper_alpha),
        };

        let mut ch = ch_opt?;
        if let Some(dk) = self.dead_key.take() {
            if ch == ' ' {
                ch = dk.as_char();
            } else if let Some(composed) = dk.compose(ch) {
                ch = composed;
            }
        }

        Some(KeyEvent {
            keycode: ch as u32,
            ch: Some(ch),
            modifiers: mods,
            pressed: true,
        })
    }

    fn map_alpha(make: u8, upper: bool) -> Option<char> {
        let low = match make {
            0x10 => 'q',
            0x11 => 'w',
            0x12 => 'e',
            0x13 => 'r',
            0x14 => 't',
            0x15 => 'y',
            0x16 => 'u',
            0x17 => 'i',
            0x18 => 'o',
            0x19 => 'p',
            0x1E => 'a',
            0x1F => 's',
            0x20 => 'd',
            0x21 => 'f',
            0x22 => 'g',
            0x23 => 'h',
            0x24 => 'j',
            0x25 => 'k',
            0x26 => 'l',
            0x2C => 'z',
            0x2D => 'x',
            0x2E => 'c',
            0x2F => 'v',
            0x30 => 'b',
            0x31 => 'n',
            0x32 => 'm',
            _ => return None,
        };
        Some(if upper { low.to_ascii_uppercase() } else { low })
    }

    fn map_abnt2(&self, make: u8, shift: bool, upper_alpha: bool) -> Option<char> {
        if self.altgr {
            match make {
                0x10 => return Some('/'),
                0x11 => return Some('?'),
                0x0D => return Some('§'),
                _ => {}
            }
        }
        if let Some(a) = Self::map_alpha(make, upper_alpha) {
            return Some(a);
        }
        let c = match make {
            0x02 => if shift { '!' } else { '1' },
            0x03 => if shift { '@' } else { '2' },
            0x04 => if shift { '#' } else { '3' },
            0x05 => if shift { '$' } else { '4' },
            0x06 => if shift { '%' } else { '5' },
            0x07 => if shift { '¨' } else { '6' },
            0x08 => if shift { '&' } else { '7' },
            0x09 => if shift { '*' } else { '8' },
            0x0A => if shift { '(' } else { '9' },
            0x0B => if shift { ')' } else { '0' },
            0x0C => if shift { '_' } else { '-' },
            0x0D => if shift { '+' } else { '=' },
            0x1B => if shift { '{' } else { '[' },
            0x27 => if shift { 'Ç' } else { 'ç' },
            0x29 => if shift { '"' } else { '\'' },
            0x2B => if shift { '}' } else { ']' },
            0x33 => if shift { '<' } else { ',' },
            0x34 => if shift { '>' } else { '.' },
            0x35 => if shift { ':' } else { ';' },
            0x37 => '*', // Numpad *
            0x39 => ' ',
            0x4A => '-', // Numpad -
            0x4E => '+', // Numpad +
            0x56 => if shift { '|' } else { '\\' },
            0x73 => if shift { '?' } else { '/' },
            _ => return None,
        };
        Some(c)
    }

    fn map_us(&self, make: u8, shift: bool, upper_alpha: bool) -> Option<char> {
        if let Some(a) = Self::map_alpha(make, upper_alpha) {
            return Some(a);
        }
        let c = match make {
            0x02 => if shift { '!' } else { '1' },
            0x03 => if shift { '@' } else { '2' },
            0x04 => if shift { '#' } else { '3' },
            0x05 => if shift { '$' } else { '4' },
            0x06 => if shift { '%' } else { '5' },
            0x07 => if shift { '^' } else { '6' },
            0x08 => if shift { '&' } else { '7' },
            0x09 => if shift { '*' } else { '8' },
            0x0A => if shift { '(' } else { '9' },
            0x0B => if shift { ')' } else { '0' },
            0x0C => if shift { '_' } else { '-' },
            0x0D => if shift { '+' } else { '=' },
            0x1A => if shift { '{' } else { '[' },
            0x1B => if shift { '}' } else { ']' },
            0x27 => if shift { ':' } else { ';' },
            0x28 => if shift { '"' } else { '\'' },
            0x29 => if shift { '~' } else { '`' },
            0x2B => if shift { '|' } else { '\\' },
            0x33 => if shift { '<' } else { ',' },
            0x34 => if shift { '>' } else { '.' },
            0x35 => if shift { '?' } else { '/' },
            0x37 => '*',
            0x39 => ' ',
            0x4A => '-',
            0x4E => '+',
            _ => return None,
        };
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abnt2_scancodes_and_dead_keys() {
        let mut dec = Ps2Decoder::new(KbdLayout::BrAbnt2);

        // '/' (0x73) and '?' (Shift + 0x73)
        assert_eq!(dec.feed(0x73).unwrap().ch, Some('/'));
        dec.feed(0x2A); // LShift down
        assert_eq!(dec.feed(0x73).unwrap().ch, Some('?'));
        dec.feed(0xAA); // LShift up

        // '\' (0x56) and '|' (Shift + 0x56)
        assert_eq!(dec.feed(0x56).unwrap().ch, Some('\\'));
        dec.feed(0x2A);
        assert_eq!(dec.feed(0x56).unwrap().ch, Some('|'));
        dec.feed(0xAA);

        // 'ç' (0x27) and 'Ç' (Shift + 0x27)
        assert_eq!(dec.feed(0x27).unwrap().ch, Some('ç'));
        dec.feed(0x2A);
        assert_eq!(dec.feed(0x27).unwrap().ch, Some('Ç'));
        dec.feed(0xAA);

        // ';' (0x35) and ':' (Shift + 0x35)
        assert_eq!(dec.feed(0x35).unwrap().ch, Some(';'));
        dec.feed(0x2A);
        assert_eq!(dec.feed(0x35).unwrap().ch, Some(':'));
        dec.feed(0xAA);

        // Dead keys: '~' (0x28) + 'a' (0x1E) => 'ã'
        assert!(dec.feed(0x28).is_none());
        assert_eq!(dec.feed(0x1E).unwrap().ch, Some('ã'));

        // Dead key: '´' (0x1A) + 'e' (0x12) => 'é'
        assert!(dec.feed(0x1A).is_none());
        assert_eq!(dec.feed(0x12).unwrap().ch, Some('é'));

        // Typing "startx"
        let mut word = alloc::string::String::new();
        for sc in [0x1F, 0x14, 0x1E, 0x13, 0x14, 0x2D] {
            word.push(dec.feed(sc).unwrap().ch.unwrap());
        }
        assert_eq!(word, "startx");
    }

    #[test]
    fn printable_chars_never_collide_with_special_keycodes() {
        let mut dec = Ps2Decoder::new(KbdLayout::BrAbnt2);
        let special = [
            keycode::DELETE,
            keycode::UP,
            keycode::DOWN,
            keycode::LEFT,
            keycode::RIGHT,
            keycode::HOME,
            keycode::END,
            keycode::PAGE_UP,
            keycode::PAGE_DOWN,
            keycode::F1,
            keycode::F2,
            keycode::F3,
            keycode::F4,
        ];
        // Test 'p'(0x19), 'q'(0x10), 'r'(0x13), 's'(0x1F), '.'(0x34)
        for sc in [0x19u8, 0x10, 0x13, 0x1F, 0x34] {
            let ev = dec.feed(sc).unwrap();
            assert!(!special.contains(&ev.keycode));
        }
    }
}
