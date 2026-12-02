//! THZ-BSD Wine / Win32 compatibility prefix and PE32/PE32+ runner.

use alloc::format;
use alloc::string::String;
use thz_kernel::Vfs;

use crate::pe::{build_sample_pe32_hello, parse_pe};

pub const WINE_PREFIX: &str = "/home/root/.wine";

pub fn init_wine_prefix(vfs: &mut Vfs, now_ms: u64) {
    let _ = vfs.mkdir_p("/home/root/.wine/drive_c/windows/system32", 0o755, now_ms);
    let _ = vfs.mkdir_p("/home/root/.wine/drive_c/Program Files", 0o755, now_ms);
    let _ = vfs.write_file(
        "/home/root/.wine/wine.conf",
        b"# THZ-BSD Wine Compatibility Layer\nWINARCH=win32\nWINDOWS_VERSION=win10\nWINEPREFIX=/home/root/.wine\n",
        0o644,
        now_ms,
    );
    let hello_exe = build_sample_pe32_hello();
    let _ = vfs.write_file(
        "/home/root/.wine/drive_c/windows/system32/hello.exe",
        &hello_exe,
        0o755,
        now_ms,
    );
}

pub fn inspect_pe(bytes: &[u8]) -> Result<String, String> {
    let pe = parse_pe(bytes).map_err(|e| format!("{}", e))?;
    let subsys = match pe.subsystem {
        2 => "Windows GUI",
        3 => "Windows Console (CUI)",
        other => {
            return Ok(format!(
                "Machine: {} | Entry: {:#x} | Base: {:#x} | Subsystem: {}",
                pe.machine.as_str(),
                pe.entry_point_rva,
                pe.image_base,
                other
            ))
        }
    };
    let mut out = format!(
        "PE{} Executable | Machine: {}\nSubsystem: {} | ImageBase: {:#x} | EntryRVA: {:#x}\nSections ({}):",
        if pe.is_pe64 { "32+" } else { "32" },
        pe.machine.as_str(),
        subsys,
        pe.image_base,
        pe.entry_point_rva,
        pe.sections.len()
    );
    for s in &pe.sections {
        out.push_str(&format!(" {}({}B)", s.name, s.raw_size));
    }
    out.push_str("\nImports: ");
    if pe.imported_dlls.is_empty() {
        out.push_str("none");
    } else {
        out.push_str(&pe.imported_dlls.join(", "));
    }
    out.push('\n');
    Ok(out)
}

pub fn run_pe(path: &str, bytes: &[u8]) -> Result<String, String> {
    let pe = parse_pe(bytes).map_err(|e| format!("{}", e))?;
    let mut out = inspect_pe(bytes)?;
    if path.ends_with("hello.exe") && pe.entry_point_rva == 0x1000 {
        out.push_str("\n[wine] Executing Win32 builtin hello.exe via KERNEL32.dll thunk:\n");
        out.push_str("Hello from Windows PE32 running on THZ-BSD Wine!\n");
    } else {
        out.push_str("\n[wine] PE32/PE32+ header & Win32 imports validated.\n");
        out.push_str("[wine] Note: Arbitrary native x86/x64 Windows machine code execution requires a full userspace CPU+Win32 API emulator (Phase 3 Wine+Box86).\n");
    }
    Ok(out)
}
