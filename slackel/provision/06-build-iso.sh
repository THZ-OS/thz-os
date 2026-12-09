#!/bin/sh
# Stage 06-export-iso: Build hybrid UEFI+BIOS Live ISO using squashfs + grub-mkrescue
set -eu

ROOTFS_TAR="$1"
OUT_ISO="$2"
STAGE="/var/tmp/thz_slackel_iso"
ROOT_TREE="$STAGE/rootfs"
ISO_ROOT="$STAGE/iso"
TMPDIR="$STAGE/tmp"
export TMPDIR

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

if ! command -v mksquashfs >/dev/null 2>&1 || ! command -v grub-mkrescue >/dev/null 2>&1 || ! command -v xorriso >/dev/null 2>&1; then
    echo "=== [06-export-iso 0/3] Installing missing WSL2 ISO tools (squashfs-tools, grub, xorriso, mtools) ==="
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq squashfs-tools grub-common grub-pc-bin grub-efi-amd64-bin xorriso mtools
fi

echo "=== [06-export-iso 1/3] Preparing squashfs rootfs ==="
rm -rf "$STAGE"
mkdir -p "$ROOT_TREE" "$ISO_ROOT/live" "$ISO_ROOT/boot/grub" "$TMPDIR"
tar -xpf "$ROOTFS_TAR" -C "$ROOT_TREE"

mksquashfs "$ROOT_TREE" "$ISO_ROOT/live/filesystem.squashfs" -comp zstd -noappend

KERNEL="$(ls "$ROOT_TREE"/boot/vmlinuz* 2>/dev/null | head -n 1 || true)"
INITRD="$(ls "$ROOT_TREE"/boot/initrd* "$ROOT_TREE"/boot/initramfs* 2>/dev/null | head -n 1 || true)"
[ -n "$KERNEL" ] && cp "$KERNEL" "$ISO_ROOT/live/vmlinuz"
[ -n "$INITRD" ] && cp "$INITRD" "$ISO_ROOT/live/initrd.img"
rm -rf "$ROOT_TREE"

echo "=== [06-export-iso 2/3] Writing GRUB Live ISO menu ==="
cat > "$ISO_ROOT/boot/grub/grub.cfg" <<'EOF'
set default=0
set timeout=3

menuentry "THZ-OS Slackel Edition (Live — Openbox Cyber Dark)" {
    linux /live/vmlinuz boot=live quiet loglevel=3
    initrd /live/initrd.img
}

menuentry "THZ-OS Slackel Edition (Safe / Verbose)" {
    linux /live/vmlinuz boot=live
    initrd /live/initrd.img
}
EOF

echo "=== [06-export-iso 3/3] Generating hybrid Live ISO ==="
grub-mkrescue -o "$OUT_ISO" -iso-level 3 -V THZ_OS_SLACKEL "$ISO_ROOT"
rm -rf "$STAGE"
echo "=== [06-export-iso] Complete: $OUT_ISO ==="
