# Lightweight Window Manager Selection Guide (Openbox vs i3wm vs Fluxbox)

Choosing the right lightweight window manager depends on target hardware (especially 32-bit legacy PCs) and user workflow:

| Window Manager | Paradigm | Typical RAM (X11/Wayland) | Legacy 386/486/586 Fit | Best Use Case |
|---|---|---|---|---|
| **Openbox** *(Wayland equiv: Labwc)* | Floating / Stacking | ~8–15 MB | Good (i486+ / i686) | Familiar desktop experience, right-click menu, clean titlebars, easiest for newcomers |
| **i3wm** *(Wayland equiv: Sway)* | Automatic Tiling | ~6–12 MB | Excellent (i386/i486+) | Keyboard-driven productivity, zero wasted pixels, ideal for terminals & small screens |
| **Fluxbox** | Retro Stacking + Panel | ~4–8 MB | Best for ultra-low RAM (8–16 MB) | Minimalist taskbar, tabs, lowest memory overhead on vintage 32-bit hardware |

## Recommendation for THZ-BSD
1. **Default Desktop (`Openbox`):** Best balance of familiarity and low overhead for general users.
2. **Legacy 32-bit / Power Users (`i3`):** Best when running on constrained 386/486/586 systems or 800x600 displays where automatic tiling eliminates window-dragging overhead.
3. **Ultra-Low RAM (`Fluxbox`):** Best for vintage hardware with minimal RAM and a classic bottom taskbar.

## Switching Live in THZ-BSD
You can switch between all three profiles live without restarting:
- Click the `[WM: Openbox]` / `[WM: i3]` / `[WM: Fluxbox]` button in the panel, or
- Run in the terminal: `thz-wm openbox`, `thz-wm i3`, or `thz-wm fluxbox` (persisted in `/etc/thz-wm.conf`).
