#!/bin/sh
# Stage 02-rootfs: Extract Slackel Openbox Live ISO squashfs modules, apply THZ-OS overlay, and pack rootfs tarball
set -eu

ISO_PATH="$1"
WORK_ROOT="$2"
OVERLAY_TAR="$3"
OUT_TAR="$4"

ISO_SRC="/var/tmp/thz_slackel_iso_src"
MOUNTED_ISO=0

cleanup() {
    umount "$WORK_ROOT/sys" 2>/dev/null || true
    umount "$WORK_ROOT/proc" 2>/dev/null || true
    umount "$WORK_ROOT/dev" 2>/dev/null || true
    if [ "$MOUNTED_ISO" -eq 1 ]; then
        umount "$ISO_SRC" 2>/dev/null || true
    fi
    rm -rf "$ISO_SRC" "$WORK_ROOT"
}
trap cleanup EXIT

if ! command -v unsquashfs >/dev/null 2>&1 || ! command -v xorriso >/dev/null 2>&1; then
    echo "=== [02-rootfs 0/5] Installing missing WSL2 tools (squashfs-tools, xorriso) ==="
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq squashfs-tools xorriso
fi

echo "=== [02-rootfs 1/5] Extracting Slackel Live ISO ==="
rm -rf "$ISO_SRC" "$WORK_ROOT"
mkdir -p "$ISO_SRC" "$WORK_ROOT"

if mount -o loop,ro "$ISO_PATH" "$ISO_SRC" 2>/dev/null; then
    MOUNTED_ISO=1
    echo "Mounted ISO via loop at $ISO_SRC"
else
    echo "Loop mount unavailable; extracting ISO via xorriso..."
    xorriso -osirrox on -indev "$ISO_PATH" -extract / "$ISO_SRC" >/dev/null 2>&1
    chmod -R u+rwX "$ISO_SRC" 2>/dev/null || true
fi

echo "=== [02-rootfs 2/5] Unpacking Slackel squashfs modules ==="
MODULES="$(find "$ISO_SRC" -type f \( -name '*.slm' -o -name '*.xzm' -o -name '*.sqf' -o -name '*.squashfs' -o -name '*.sfs' \) | sort)"
if [ -z "$MODULES" ]; then
    echo "ERROR: No squashfs modules found in $ISO_SRC" >&2
    find "$ISO_SRC" -maxdepth 3 >&2
    exit 1
fi

for mod in $MODULES; do
    echo "  Extracting module: $(basename "$mod")"
    unsquashfs -f -d "$WORK_ROOT" "$mod" >/dev/null
done

echo "=== [02-rootfs 3/5] Ensuring kernel & initrd in /boot ==="
mkdir -p "$WORK_ROOT/boot"
if ! ls "$WORK_ROOT"/boot/vmlinuz* >/dev/null 2>&1; then
    ISO_KERNEL="$(find "$ISO_SRC/boot" -maxdepth 2 -type f -name 'vmlinuz*' 2>/dev/null | head -n 1 || true)"
    if [ -n "$ISO_KERNEL" ]; then
        cp -a "$ISO_KERNEL" "$WORK_ROOT/boot/vmlinuz-slackel"
    fi
fi
if ! ls "$WORK_ROOT"/boot/initrd* "$WORK_ROOT"/boot/initramfs* >/dev/null 2>&1; then
    ISO_INITRD="$(find "$ISO_SRC/boot" -maxdepth 2 -type f \( -name 'initrd*' -o -name 'initramfs*' \) 2>/dev/null | head -n 1 || true)"
    if [ -n "$ISO_INITRD" ]; then
        cp -a "$ISO_INITRD" "$WORK_ROOT/boot/initrd-slackel.img"
    fi
fi

if [ "$MOUNTED_ISO" -eq 1 ]; then
    umount "$ISO_SRC" 2>/dev/null || true
    MOUNTED_ISO=0
fi
rm -rf "$ISO_SRC"

echo "=== [02-rootfs 4/5] Applying THZ-OS Cyber Dark overlay & configuring users ==="
tar -xf "$OVERLAY_TAR" -C "$WORK_ROOT"
chmod +x \
    "$WORK_ROOT/usr/local/bin/thz-fetch" \
    "$WORK_ROOT/usr/local/bin/thz-update" \
    "$WORK_ROOT/etc/skel/.config/openbox/autostart" || true

if [ -f "$WORK_ROOT/etc/default/grub.thz" ]; then
    mkdir -p "$WORK_ROOT/etc/default"
    cp "$WORK_ROOT/etc/default/grub.thz" "$WORK_ROOT/etc/default/grub"
fi

if [ -f "$WORK_ROOT/etc/inittab" ]; then
    if ! grep -q '^s0:.*ttyS0' "$WORK_ROOT/etc/inittab"; then
        printf '\ns0:12345:respawn:/sbin/agetty -L ttyS0 115200 vt100\n' >> "$WORK_ROOT/etc/inittab"
    fi
fi

mount --bind /dev "$WORK_ROOT/dev"
mount --bind /proc "$WORK_ROOT/proc"
mount --bind /sys "$WORK_ROOT/sys"

chroot "$WORK_ROOT" /bin/sh -c '
    set -eu
    if ! id thz >/dev/null 2>&1; then
        useradd -m -G wheel,video,audio,plugdev -s /bin/bash thz 2>/dev/null || useradd -m -s /bin/sh thz
    fi
    echo "thz:thzbsd" | chpasswd
    echo "root:thzbsd" | chpasswd
    mkdir -p /home/thz
    cp -a /etc/skel/. /home/thz/ 2>/dev/null || true
    chown -R thz:users /home/thz 2>/dev/null || chown -R thz:thz /home/thz 2>/dev/null || true
'

umount "$WORK_ROOT/sys" 2>/dev/null || true
umount "$WORK_ROOT/proc" 2>/dev/null || true
umount "$WORK_ROOT/dev" 2>/dev/null || true

echo "=== [02-rootfs 5/5] Packing provisioned rootfs tarball ==="
tar -cpf "$OUT_TAR" -C "$WORK_ROOT" .
rm -rf "$WORK_ROOT"
trap - EXIT
echo "=== [02-rootfs] Complete: $OUT_TAR ==="
