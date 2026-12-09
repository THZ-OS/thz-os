#!/bin/sh
# Stage 03-disk-image: Build bootable GPT raw disk (BIOS + UEFI ESP + ext4 + GRUB2) from provisioned rootfs
set -eu

ROOTFS_TAR="$1"
RAW_IMG="$2"
SIZE_GB="${3:-16}"
GRUB_DEFAULT_SRC="${4:-}"
MNT="/mnt/thz_chimera_disk"

if ! command -v parted >/dev/null 2>&1 || ! command -v mkfs.fat >/dev/null 2>&1 || ! command -v mkfs.ext4 >/dev/null 2>&1; then
    echo "=== [03-disk-image 0/4] Installing missing WSL2 disk tools (parted, dosfstools, e2fsprogs) ==="
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq parted dosfstools e2fsprogs
fi

echo "=== [03-disk-image 1/4] Creating ${SIZE_GB}G GPT raw disk image ==="
rm -f "$RAW_IMG"
truncate -s "${SIZE_GB}G" "$RAW_IMG"

parted -s "$RAW_IMG" mklabel gpt
parted -s "$RAW_IMG" mkpart bios_grub 1MiB 3MiB
parted -s "$RAW_IMG" set 1 bios_grub on
parted -s "$RAW_IMG" mkpart ESP fat32 3MiB 263MiB
parted -s "$RAW_IMG" set 2 esp on
parted -s "$RAW_IMG" mkpart primary ext4 263MiB 100%

LOOP_DEV="$(losetup --find --show --partscan "$RAW_IMG")"
cleanup() {
    umount "$MNT/sys" 2>/dev/null || true
    umount "$MNT/proc" 2>/dev/null || true
    umount "$MNT/dev" 2>/dev/null || true
    umount "$MNT/boot/efi" 2>/dev/null || true
    umount "$MNT" 2>/dev/null || true
    losetup -d "$LOOP_DEV" 2>/dev/null || true
}
trap cleanup EXIT

mkfs.fat -F 32 -n THZEFI "${LOOP_DEV}p2"
mkfs.ext4 -F -L THZROOT "${LOOP_DEV}p3"

echo "=== [03-disk-image 2/4] Extracting provisioned rootfs ==="
mkdir -p "$MNT"
mount "${LOOP_DEV}p3" "$MNT"
mkdir -p "$MNT/boot/efi"
mount "${LOOP_DEV}p2" "$MNT/boot/efi"
tar -xpf "$ROOTFS_TAR" -C "$MNT"

echo "=== [03-disk-image 3/4] Writing /etc/fstab ==="
ROOT_UUID="$(blkid -s UUID -o value "${LOOP_DEV}p3")"
EFI_UUID="$(blkid -s UUID -o value "${LOOP_DEV}p2")"
cat > "$MNT/etc/fstab" <<EOF
UUID=${ROOT_UUID}  /          ext4  defaults,noatime  0 1
UUID=${EFI_UUID}   /boot/efi  vfat  umask=0077        0 2
EOF

if [ -n "$GRUB_DEFAULT_SRC" ] && [ -f "$GRUB_DEFAULT_SRC" ]; then
    mkdir -p "$MNT/etc/default"
    cp "$GRUB_DEFAULT_SRC" "$MNT/etc/default/grub"
fi

echo "=== [03-disk-image 4/4] Installing GRUB2 (BIOS + UEFI) ==="
mount --bind /dev "$MNT/dev"
mount --bind /proc "$MNT/proc"
mount --bind /sys "$MNT/sys"

chroot "$MNT" /bin/sh -c "
    grub-install --target=i386-pc '$LOOP_DEV' || true
    grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=THZ-OS --removable || true
    grub-mkconfig -o /boot/grub/grub.cfg
"
sync
echo "=== [03-disk-image] Complete: $RAW_IMG ==="
