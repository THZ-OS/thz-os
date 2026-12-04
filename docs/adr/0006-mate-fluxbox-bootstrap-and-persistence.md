# ADR 0006: Self-Contained MATE & Fluxbox `.thzpkg` Packages, First-Boot Bootstrap, and Auto-Persistence

- **Status:** Accepted
- **Date:** 2026-12-04
- **Project:** THZ-BSD (`THZ-TinyOS`)

## Context

In addition to `WmProfile::Mate` and `WmProfile::Fluxbox` compositor modes, the system must actually have `mate-desktop` and `fluxbox` present as real installed `.thzpkg` packages (with session binaries, `.desktop` files, and user/system configs), perform an automatic first-boot bootstrap if they are not yet installed, and persist the bootstrapped filesystem automatically in the browser VMM so configuration is preserved across reloads.

## Architectural Decision

1. **Real `.thzpkg` Packages in `/var/cache/thzpkg/` (`crates/thz-pkg/src/repo.rs`):**
   - `mate-desktop-1.0.0.thzpkg`: installs `/usr/local/bin/mate-session`, `/usr/local/bin/mate-terminal`, `/usr/local/bin/caja`, `/usr/local/bin/pluma`, `/usr/local/bin/mate-system-monitor`, `/usr/local/share/xsessions/mate.desktop`, and `/etc/xdg/mate/panel.conf`.
   - `fluxbox-1.3.7.thzpkg`: installs `/usr/local/bin/fluxbox`, `/usr/local/bin/startfluxbox`, `/usr/local/share/xsessions/fluxbox.desktop`, `/home/root/.fluxbox/init`, `/home/root/.fluxbox/menu`, and `/home/root/.fluxbox/keys`.
2. **Idempotent First-Boot Bootstrap (`crates/thz-userland/src/init.rs`):**
   - On boot, `/sbin/init` checks `/var/db/thzpkg/*.meta` for `mate-desktop`, `fluxbox`, `bsd-fetch`, `forensic-kit`, `sec-audit`, and `dev-toolkit`.
   - Any missing package is automatically installed from `/var/cache/thzpkg/` and logged to `dmesg` and `ttyv0`. If already present (e.g. restored from a persistent VFS snapshot), re-installation is skipped.
3. **Compositor Integration (`crates/thz-wayland/src/compositor.rs`):**
   - `WaylandCompositor` checks `/usr/local/bin/mate-session` and `/usr/local/bin/fluxbox` presence and reads `/etc/xdg/mate/panel.conf` and `/home/root/.fluxbox/init`.
4. **Automatic Browser VFS Persistence (`web/src/main.ts`):**
   - Exports and saves the VFS snapshot to IndexedDB automatically after boot/bootstrap, periodically (every 10 seconds), and on `beforeunload`, while keeping manual `Save VFS` / `Reset VFS` controls.
