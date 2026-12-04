import "./style.css";
import { clearVfsSnapshot, loadVfsSnapshot, saveVfsSnapshot } from "./vfs-storage";

interface ThzWasmExports {
  memory: WebAssembly.Memory;
  vm_init(width: number, height: number, seed: bigint, epochMs: number): void;
  vm_tick(nowMs: number): number;
  vm_resize(width: number, height: number): void;
  vm_key_event(keycode: number, ch: number, modifiers: number, pressed: number): void;
  vm_mouse_event(x: number, y: number, buttons: number, wheelY: number): void;
  vm_fb_ptr(): number;
  vm_fb_width(): number;
  vm_fb_height(): number;
  vm_fb_len(): number;
  vm_serial_read(bufPtr: number, maxLen: number): number;
  vm_paste_text(ptr: number, len: number): void;
  vm_alloc(len: number): number;
  vm_free(ptr: number, len: number): void;
  vm_get_telemetry(outPtr: number): void;
  vm_reboot(singleUser: number): void;
  vm_switch_vt(vtIdx: number): void;
  vm_snapshot_export(): number;
  vm_snapshot_ptr(): number;
  vm_snapshot_import(ptr: number, len: number): number;
  vm_upload_file(pathPtr: number, pathLen: number, dataPtr: number, dataLen: number): number;
}

const canvas = document.getElementById("fb-canvas") as HTMLCanvasElement;
const ctx = canvas.getContext("2d", { alpha: false })!;
const telemetryEl = document.getElementById("vmm-telemetry")!;
const serialDrawer = document.getElementById("serial-drawer")!;
const serialOutput = document.getElementById("serial-output")!;
const vtButtons = Array.from(document.querySelectorAll<HTMLButtonElement>(".vt-btn"));

let wasm: ThzWasmExports;
let lastBuffer: ArrayBuffer | null = null;
let cachedImageData: ImageData | null = null;
let cachedW = 0;
let cachedH = 0;

let serialScratchPtr = 0;
let telemetryPtr = 0;
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function mapKeyCode(e: KeyboardEvent): number {
  switch (e.key) {
    case "Enter":
      return 13;
    case "Backspace":
      return 8;
    case "Tab":
      return 9;
    case "Escape":
      return 27;
    case "Delete":
      return 0x1001;
    case "ArrowUp":
      return 0x1002;
    case "ArrowDown":
      return 0x1003;
    case "ArrowLeft":
      return 0x1004;
    case "ArrowRight":
      return 0x1005;
    case "Home":
      return 0x1006;
    case "End":
      return 0x1007;
    case "PageUp":
      return 0x1008;
    case "PageDown":
      return 0x1009;
    case "F1":
      return 0x1011;
    case "F2":
      return 0x1012;
    case "F3":
      return 0x1013;
    case "F4":
      return 0x1014;
    default:
      return e.keyCode || 0;
  }
}

function getModifiers(e: KeyboardEvent): number {
  let m = 0;
  if (e.shiftKey) m |= 1;
  if (e.ctrlKey) m |= 2;
  if (e.altKey) m |= 4;
  if (e.metaKey) m |= 8;
  return m;
}

function blitFramebuffer() {
  const ptr = wasm.vm_fb_ptr();
  const w = wasm.vm_fb_width();
  const h = wasm.vm_fb_height();
  const len = wasm.vm_fb_len();
  if (!ptr || w === 0 || h === 0 || len === 0) return;

  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }

  const buf = wasm.memory.buffer;
  if (buf !== lastBuffer || !cachedImageData || cachedW !== w || cachedH !== h) {
    lastBuffer = buf;
    cachedW = w;
    cachedH = h;
    const view = new Uint8ClampedArray(buf, ptr, len);
    cachedImageData = new ImageData(view, w, h);
  }
  ctx.putImageData(cachedImageData, 0, 0);
}

function pollSerial() {
  const n = wasm.vm_serial_read(serialScratchPtr, 2048);
  if (n > 0) {
    const bytes = new Uint8Array(wasm.memory.buffer, serialScratchPtr, n);
    serialOutput.textContent += decoder.decode(bytes);
    serialOutput.scrollTop = serialOutput.scrollHeight;
  }
}

function updateTelemetry(fps: number) {
  wasm.vm_get_telemetry(telemetryPtr);
  const tel = new Uint32Array(wasm.memory.buffer, telemetryPtr, 8);
  const stateNames = ["loader", "boot", "running", "halted"];
  const stateName = stateNames[tel[0]] ?? "unknown";
  const procs = tel[1];
  const memUsedMb = (tel[2] / 1024).toFixed(1);
  const memTotalMb = Math.round(tel[3] / 1024);
  const syscalls = tel[4];
  const uptime = tel[6];
  const activeVt = tel[7];

  telemetryEl.textContent = `${stateName} | ${fps} fps | procs:${procs} | mem:${memUsedMb}/${memTotalMb}MB | sys:${syscalls} | up:${uptime}s`;
  for (const btn of vtButtons) {
    const vt = Number(btn.dataset.vt);
    btn.classList.toggle("active", vt === activeVt);
  }
}

async function boot() {
  const resp = await fetch("/thz_wasm.wasm");
  if (!resp.ok) {
    telemetryEl.textContent = `Failed to load thz_wasm.wasm (${resp.status})`;
    return;
  }
  const bytes = await resp.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, {
    env: {
      host_now_ms: () => performance.now(),
    },
  });
  wasm = instance.exports as unknown as ThzWasmExports;

  serialScratchPtr = wasm.vm_alloc(2048);
  telemetryPtr = wasm.vm_alloc(32);

  const rect = canvas.getBoundingClientRect();
  const initW = Math.max(800, Math.floor(rect.width || 1280));
  const initH = Math.max(500, Math.floor(rect.height || 760));
  const seed = BigInt(Math.floor(Math.random() * 0xffffffff)) | (BigInt(Date.now() & 0xffffffff) << 32n);

  wasm.vm_init(initW, initH, seed, Date.now());

  // Restore saved VFS snapshot if available
  try {
    const snap = await loadVfsSnapshot();
    if (snap && snap.length > 8) {
      const p = wasm.vm_alloc(snap.length);
      new Uint8Array(wasm.memory.buffer, p, snap.length).set(snap);
      wasm.vm_snapshot_import(p, snap.length);
      wasm.vm_free(p, snap.length);
    }
  } catch {
    // Ignore storage errors in private browsing
  }

  canvas.focus();

  // Keyboard capture
  canvas.addEventListener("keydown", (e) => {
    if (e.key === "F11" || e.key === "F12") return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") return;
    e.preventDefault();
    const ch = e.key.length === 1 ? e.key.charCodeAt(0) : 0;
    wasm.vm_key_event(mapKeyCode(e), ch, getModifiers(e), 1);
  });

  canvas.addEventListener("keyup", (e) => {
    const ch = e.key.length === 1 ? e.key.charCodeAt(0) : 0;
    wasm.vm_key_event(mapKeyCode(e), ch, getModifiers(e), 0);
  });

  window.addEventListener("paste", (e) => {
    const text = e.clipboardData?.getData("text");
    if (!text) return;
    const encoded = encoder.encode(text);
    const p = wasm.vm_alloc(encoded.length);
    new Uint8Array(wasm.memory.buffer, p, encoded.length).set(encoded);
    wasm.vm_paste_text(p, encoded.length);
    wasm.vm_free(p, encoded.length);
  });

  // Mouse capture
  const sendMouse = (e: MouseEvent, wheelY = 0) => {
    const r = canvas.getBoundingClientRect();
    const x = Math.round(((e.clientX - r.left) / r.width) * canvas.width);
    const y = Math.round(((e.clientY - r.top) / r.height) * canvas.height);
    wasm.vm_mouse_event(x, y, e.buttons, wheelY);
  };

  canvas.addEventListener("mousemove", (e) => sendMouse(e));
  canvas.addEventListener("mousedown", (e) => {
    canvas.focus();
    sendMouse(e);
  });
  canvas.addEventListener("mouseup", (e) => sendMouse(e));
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      sendMouse(e, Math.sign(e.deltaY));
    },
    { passive: false }
  );

  // Resize observer
  const ro = new ResizeObserver((entries) => {
    for (const entry of entries) {
      const w = Math.max(640, Math.floor(entry.contentRect.width));
      const h = Math.max(400, Math.floor(entry.contentRect.height));
      wasm.vm_resize(w, h);
    }
  });
  ro.observe(document.getElementById("screen-wrap")!);

  // VMM Toolbar controls
  document.getElementById("btn-reboot")!.addEventListener("click", () => {
    serialOutput.textContent = "";
    wasm.vm_reboot(0);
    canvas.focus();
  });

  document.getElementById("btn-single")!.addEventListener("click", () => {
    serialOutput.textContent = "";
    wasm.vm_reboot(1);
    canvas.focus();
  });

  for (const btn of vtButtons) {
    btn.addEventListener("click", () => {
      wasm.vm_switch_vt(Number(btn.dataset.vt));
      canvas.focus();
    });
  }

  document.getElementById("btn-serial")!.addEventListener("click", () => {
    serialDrawer.classList.toggle("hidden");
  });
  document.getElementById("btn-close-serial")!.addEventListener("click", () => {
    serialDrawer.classList.add("hidden");
    canvas.focus();
  });

  document.getElementById("btn-save-vfs")!.addEventListener("click", async () => {
    const len = wasm.vm_snapshot_export();
    if (len > 0) {
      const ptr = wasm.vm_snapshot_ptr();
      const copy = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
      await saveVfsSnapshot(copy);
      telemetryEl.textContent = `VFS snapshot saved (${copy.length} bytes)`;
    }
    canvas.focus();
  });

  const autoSaveVfs = async () => {
    try {
      wasm.vm_get_telemetry(telemetryPtr);
      const tel = new Uint32Array(wasm.memory.buffer, telemetryPtr, 8);
      if (tel[0] !== 2) return; // Save only when kernel is Running
      const len = wasm.vm_snapshot_export();
      if (len > 0) {
        const ptr = wasm.vm_snapshot_ptr();
        const copy = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
        await saveVfsSnapshot(copy);
      }
    } catch {
      // Ignore storage errors
    }
  };
  window.setInterval(autoSaveVfs, 10_000);
  window.addEventListener("beforeunload", () => {
    void autoSaveVfs();
  });

  document.getElementById("btn-clear-vfs")!.addEventListener("click", async () => {
    await clearVfsSnapshot();
    telemetryEl.textContent = "Saved VFS snapshot cleared";
    canvas.focus();
  });

  const pkgInput = document.getElementById("pkg-file-input") as HTMLInputElement;
  document.getElementById("btn-upload-pkg")!.addEventListener("click", () => {
    pkgInput.click();
  });
  pkgInput.addEventListener("change", async () => {
    const file = pkgInput.files?.[0];
    pkgInput.value = "";
    if (!file) return;
    const data = new Uint8Array(await file.arrayBuffer());
    const vfsPath = encoder.encode(`/var/cache/thzpkg/${file.name}`);
    const pPath = wasm.vm_alloc(vfsPath.length);
    const pData = wasm.vm_alloc(data.length);
    new Uint8Array(wasm.memory.buffer, pPath, vfsPath.length).set(vfsPath);
    new Uint8Array(wasm.memory.buffer, pData, data.length).set(data);
    const ok = wasm.vm_upload_file(pPath, vfsPath.length, pData, data.length);
    wasm.vm_free(pPath, vfsPath.length);
    wasm.vm_free(pData, data.length);
    telemetryEl.textContent = ok
      ? `Uploaded ${file.name} -> /var/cache/thzpkg/`
      : `Upload failed (boot OS first)`;
    canvas.focus();
  });

  document.getElementById("btn-fullscreen")!.addEventListener("click", () => {
    const wrap = document.getElementById("screen-wrap")!;
    if (!document.fullscreenElement) {
      wrap.requestFullscreen().catch(() => {});
    } else {
      document.exitFullscreen().catch(() => {});
    }
    canvas.focus();
  });

  // 60fps VMM loop
  let frames = 0;
  let lastFpsTime = performance.now();
  let currentFps = 60;

  const frame = (now: number) => {
    const dirty = wasm.vm_tick(now);
    if (dirty) {
      blitFramebuffer();
    }
    pollSerial();

    frames++;
    if (now - lastFpsTime >= 500) {
      currentFps = Math.round((frames * 1000) / (now - lastFpsTime));
      frames = 0;
      lastFpsTime = now;
      updateTelemetry(currentFps);
    }
    requestAnimationFrame(frame);
  };

  requestAnimationFrame(frame);
}

boot();
