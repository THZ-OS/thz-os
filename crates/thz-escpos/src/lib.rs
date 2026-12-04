#![cfg_attr(not(test), no_std)]

//! `thz-escpos`: Pure-Rust `no_std` ESC/POS thermal printer protocol builder,
//! command disassembler, and visual receipt stream parser.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left = 0,
    Center = 1,
    Right = 2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiptItem {
    Line {
        text: String,
        align: Align,
        bold: bool,
        underline: bool,
        double_w: bool,
        double_h: bool,
    },
    Barcode {
        data: String,
    },
    Raster {
        width: u16,
        height: u16,
        bits: Vec<u8>,
    },
    Feed(u8),
    Cut,
}

pub struct EscPosBuilder {
    buf: Vec<u8>,
}

impl EscPosBuilder {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn init(&mut self) -> &mut Self {
        self.buf.extend_from_slice(&[0x1B, 0x40]);
        self
    }

    pub fn align(&mut self, align: Align) -> &mut Self {
        self.buf.extend_from_slice(&[0x1B, 0x61, align as u8]);
        self
    }

    pub fn bold(&mut self, on: bool) -> &mut Self {
        self.buf.extend_from_slice(&[0x1B, 0x45, if on { 1 } else { 0 }]);
        self
    }

    pub fn underline(&mut self, on: bool) -> &mut Self {
        self.buf.extend_from_slice(&[0x1B, 0x2D, if on { 1 } else { 0 }]);
        self
    }

    pub fn double_size(&mut self, w: bool, h: bool) -> &mut Self {
        let n = (if w { 0x10 } else { 0 }) | (if h { 0x01 } else { 0 });
        self.buf.extend_from_slice(&[0x1D, 0x21, n]);
        self
    }

    pub fn text_ln(&mut self, text: &str) -> &mut Self {
        for &b in text.as_bytes() {
            if b >= 0x20 || b == b'\t' {
                self.buf.push(b);
            }
        }
        self.buf.push(b'\n');
        self
    }

    pub fn rule(&mut self, width: usize) -> &mut Self {
        let mut s = String::with_capacity(width);
        for _ in 0..width {
            s.push('-');
        }
        self.text_ln(&s)
    }

    /// GS k m n d1..dn (Code128, m = 73 / 0x49)
    pub fn barcode_code128(&mut self, data: &str) -> &mut Self {
        let bytes = data.as_bytes();
        let len = bytes.len().min(64);
        self.buf.extend_from_slice(&[0x1D, 0x6B, 0x49, len as u8]);
        self.buf.extend_from_slice(&bytes[..len]);
        self
    }

    /// GS v 0 m xL xH yL yH d1..dk (1-bit raster image)
    pub fn raster_mono(&mut self, width_px: u16, height_px: u16, bits: &[u8]) -> &mut Self {
        let x_bytes = ((width_px as usize) + 7) / 8;
        let expected = x_bytes * (height_px as usize);
        let xl = (x_bytes & 0xFF) as u8;
        let xh = ((x_bytes >> 8) & 0xFF) as u8;
        let yl = (height_px & 0xFF) as u8;
        let yh = ((height_px >> 8) & 0xFF) as u8;
        self.buf.extend_from_slice(&[0x1D, 0x76, 0x30, 0x00, xl, xh, yl, yh]);
        for i in 0..expected {
            self.buf.push(bits.get(i).copied().unwrap_or(0));
        }
        self
    }

    pub fn feed(&mut self, lines: u8) -> &mut Self {
        self.buf.extend_from_slice(&[0x1B, 0x64, lines]);
        self
    }

    pub fn cut(&mut self) -> &mut Self {
        self.buf.extend_from_slice(&[0x1D, 0x56, 0x00]);
        self
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Parse an ESC/POS byte stream into high-level `ReceiptItem`s for thermal preview rendering.
pub fn parse_escpos(stream: &[u8]) -> Vec<ReceiptItem> {
    let mut items = Vec::new();
    let mut align = Align::Left;
    let mut bold = false;
    let mut underline = false;
    let mut double_w = false;
    let mut double_h = false;
    let mut cur_line = String::new();
    let mut i = 0usize;

    let flush_line = |line: &mut String,
                      out: &mut Vec<ReceiptItem>,
                      align: Align,
                      bold: bool,
                      underline: bool,
                      dw: bool,
                      dh: bool| {
        if !line.is_empty() {
            out.push(ReceiptItem::Line {
                text: core::mem::take(line),
                align,
                bold,
                underline,
                double_w: dw,
                double_h: dh,
            });
        }
    };

    while i < stream.len() {
        let b = stream[i];
        match b {
            0x1B if i + 1 < stream.len() => {
                let cmd = stream[i + 1];
                match cmd {
                    0x40 => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        align = Align::Left;
                        bold = false;
                        underline = false;
                        double_w = false;
                        double_h = false;
                        i += 2;
                    }
                    0x61 if i + 2 < stream.len() => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        align = match stream[i + 2] & 3 {
                            1 => Align::Center,
                            2 => Align::Right,
                            _ => Align::Left,
                        };
                        i += 3;
                    }
                    0x45 if i + 2 < stream.len() => {
                        bold = (stream[i + 2] & 1) != 0;
                        i += 3;
                    }
                    0x2D if i + 2 < stream.len() => {
                        underline = (stream[i + 2] & 3) != 0;
                        i += 3;
                    }
                    0x64 if i + 2 < stream.len() => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        items.push(ReceiptItem::Feed(stream[i + 2]));
                        i += 3;
                    }
                    _ => i += 2,
                }
            }
            0x1D if i + 1 < stream.len() => {
                let cmd = stream[i + 1];
                match cmd {
                    0x21 if i + 2 < stream.len() => {
                        let n = stream[i + 2];
                        double_w = (n & 0x10) != 0;
                        double_h = (n & 0x01) != 0;
                        i += 3;
                    }
                    0x56 if i + 2 < stream.len() => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        items.push(ReceiptItem::Cut);
                        i += 3;
                    }
                    0x6B if i + 3 < stream.len() && stream[i + 2] == 0x49 => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        let len = stream[i + 3] as usize;
                        let start = i + 4;
                        let end = (start + len).min(stream.len());
                        let data = String::from_utf8_lossy(&stream[start..end]).into_owned();
                        items.push(ReceiptItem::Barcode { data });
                        i = end;
                    }
                    0x76 if i + 7 < stream.len() && stream[i + 2] == 0x30 => {
                        flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                        let x_bytes = u16::from_le_bytes([stream[i + 4], stream[i + 5]]);
                        let y_px = u16::from_le_bytes([stream[i + 6], stream[i + 7]]);
                        let total = (x_bytes as usize) * (y_px as usize);
                        let start = i + 8;
                        let end = (start + total).min(stream.len());
                        items.push(ReceiptItem::Raster {
                            width: x_bytes * 8,
                            height: y_px,
                            bits: stream[start..end].to_vec(),
                        });
                        i = end;
                    }
                    _ => i += 2,
                }
            }
            b'\n' => {
                if cur_line.is_empty() {
                    items.push(ReceiptItem::Feed(1));
                } else {
                    flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
                }
                i += 1;
            }
            b'\r' => i += 1,
            0x20..=0x7E => {
                cur_line.push(b as char);
                i += 1;
            }
            _ => i += 1,
        }
    }
    flush_line(&mut cur_line, &mut items, align, bold, underline, double_w, double_h);
    items
}

/// Disassemble an ESC/POS byte stream into a readable opcode-by-opcode listing.
pub fn inspect_escpos(stream: &[u8]) -> String {
    let items = parse_escpos(stream);
    let mut out = format!("ESC/POS Stream: {} bytes, {} decoded item(s)\n", stream.len(), items.len());
    for (idx, it) in items.iter().enumerate() {
        match it {
            ReceiptItem::Line { text, align, bold, double_h, .. } => {
                out.push_str(&format!(
                    "  [{:02}] TEXT ({:?}{}{}) \"{}\"\n",
                    idx,
                    align,
                    if *bold { ",B" } else { "" },
                    if *double_h { ",2H" } else { "" },
                    text
                ));
            }
            ReceiptItem::Barcode { data } => {
                out.push_str(&format!("  [{:02}] BARCODE(Code128) \"{}\"\n", idx, data));
            }
            ReceiptItem::Raster { width, height, bits } => {
                out.push_str(&format!("  [{:02}] RASTER {}x{} px ({} B)\n", idx, width, height, bits.len()));
            }
            ReceiptItem::Feed(n) => {
                out.push_str(&format!("  [{:02}] FEED {}\n", idx, n));
            }
            ReceiptItem::Cut => {
                out.push_str(&format!("  [{:02}] FULL_CUT\n", idx));
            }
        }
    }
    out
}

/// Generate a THZ-BSD hardware & ESC/POS self-test ticket with 1-bit crest raster.
pub fn build_selftest_ticket(arch: &str, release: &str) -> Vec<u8> {
    // 48x8 px (6 bytes per row) THZ crest bitmap
    let crest: [u8; 48] = [
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0x80, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x9F, 0xF0, 0xC6, 0x3F, 0x80, 0x01,
        0x86, 0x00, 0xC6, 0x03, 0x00, 0x01,
        0x86, 0x00, 0xFE, 0x06, 0x00, 0x01,
        0x86, 0x00, 0xC6, 0x0C, 0x00, 0x01,
        0x86, 0x00, 0xC6, 0x3F, 0x80, 0x01,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    ];
    let mut b = EscPosBuilder::new();
    b.init()
        .align(Align::Center)
        .raster_mono(48, 8, &crest)
        .feed(1)
        .bold(true)
        .double_size(false, true)
        .text_ln("THZ-BSD THERMAL SELF-TEST")
        .double_size(false, false)
        .bold(false)
        .text_ln("ESC/POS Engine (no_std)")
        .rule(32)
        .align(Align::Left)
        .text_ln(&format!("Release : {}", release))
        .text_ln(&format!("Arch    : {}", arch))
        .text_ln("Port    : COM1 / UART0 115200 8N1")
        .text_ln("Status  : READY / ONLINE")
        .rule(32)
        .align(Align::Center)
        .barcode_code128("THZ-BSD-10-OK")
        .feed(2)
        .cut();
    b.into_bytes()
}

/// Generate a thermal Chain-of-Custody receipt ticket.
pub fn build_custody_ticket(
    case_id: &str,
    merkle_root: &str,
    file_count: usize,
    epoch_s: u64,
) -> Vec<u8> {
    let short_root = if merkle_root.len() > 24 {
        &merkle_root[..24]
    } else {
        merkle_root
    };
    let mut b = EscPosBuilder::new();
    b.init()
        .align(Align::Center)
        .bold(true)
        .double_size(false, true)
        .text_ln("CHAIN OF CUSTODY")
        .double_size(false, false)
        .bold(false)
        .text_ln("THZ-BSD Digital Forensics")
        .rule(32)
        .align(Align::Left)
        .text_ln(&format!("Case ID  : {}", case_id))
        .text_ln(&format!("Epoch (s): {}", epoch_s))
        .text_ln(&format!("Artifacts: {}", file_count))
        .text_ln("Merkle SHA-256:")
        .bold(true)
        .text_ln(short_root)
        .bold(false)
        .rule(32)
        .align(Align::Center)
        .barcode_code128(case_id)
        .feed(2)
        .cut();
    b.into_bytes()
}

/// Generate a custom thermal text ticket.
pub fn build_custom_ticket(title: &str, body_lines: &[&str]) -> Vec<u8> {
    let mut b = EscPosBuilder::new();
    b.init()
        .align(Align::Center)
        .bold(true)
        .text_ln(title)
        .bold(false)
        .rule(32)
        .align(Align::Left);
    for l in body_lines {
        b.text_ln(l);
    }
    b.rule(32).feed(2).cut();
    b.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_selftest_and_custody_tickets() {
        let raw = build_selftest_ticket("amd64", "1.0-RELEASE");
        let items = parse_escpos(&raw);
        assert!(items.iter().any(|i| matches!(i, ReceiptItem::Raster { width: 48, height: 8, .. })));
        assert!(items.iter().any(|i| matches!(i, ReceiptItem::Barcode { data } if data == "THZ-BSD-10-OK")));
        assert!(matches!(items.last(), Some(ReceiptItem::Cut)));

        let custody = build_custody_ticket("CASE-99", "abcdef0123456789abcdef0123456789", 4, 1700000000);
        let listing = inspect_escpos(&custody);
        assert!(listing.contains("CHAIN OF CUSTODY"));
        assert!(listing.contains("CASE-99"));
    }
}
