# ADR 0005: GhostBSD-Inspired MATE Desktop, Developer & Blue/Red Team Forensics Toolkit

- **Status:** Accepted
- **Date:** 2026-12-04
- **Project:** THZ-BSD (`THZ-TinyOS`)

## Context

Following GhostBSD principles (lightweight, functional, out-of-the-box, batteries-included) while targeting **Software Developers**, **Cybersecurity (Blue/Red Team)**, and **Digital Forensics (Perícia Forense Computacional)**, THZ-BSD needs:
1. A classic **MATE-inspired** desktop layout as the default out-of-the-box experience (`WmProfile::Mate`).
2. Built-in cryptographic hashing (FIPS 180-4 SHA-256) and forensic analysis tools (`hexdump`, `strings`, `base64`, `forensics` triage) in `no_std` + `alloc`.
3. Batteries-included security and developer `.thzpkg` packages seeded and ready out-of-the-box (`forensic-kit`, `sec-audit`, `dev-toolkit`).

## Architectural Decision

1. **`crates/thz-forensics` (`no_std` + `alloc`):**
   - Implements FIPS 180-4 SHA-256 verified against NIST vectors, canonical `hexdump`, ASCII `strings` carving, `base64` encode/decode, and automated `forensic_triage()` inspecting VFS artifacts, processes, `sysctl` hardening, and installed `.thzpkg` records.
2. **GhostBSD-Style MATE Desktop (`crates/thz-wayland`):**
   - `WmProfile::Mate` is the default desktop profile (`/etc/thz-wm.conf` = `mate`), featuring a top `Applications` + quick-launch bar and a bottom MATE taskbar with `Show Desktop`, clickable window buttons (focus/restore/minimize), and 4-workspace pager.
3. **Technical Transparency:**
   - Network commands (`ifconfig`, `netstat`) truthfully report the virtualized `lo0` loopback and browser/bare-metal NIC boundary without fabricating external network packets.
