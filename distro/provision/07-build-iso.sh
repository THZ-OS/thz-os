#!/bin/sh
# Stage 07-export-iso: Build hybrid UEFI+BIOS Live ISO natively on FreeBSD using makefs
# Expects target system disk attached as /dev/vtbd1 (or /dev/ada1) and output disk as /dev/vtbd2
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

SRC_MNT="/mnt/thz_src"
STAGE_DIR="/tmp/thz_iso_root"
OUT_ISO="/tmp/thz-bsd-native-amd64-live.iso"

echo "=== [07-export-iso 1/5] Locating target system partition ==="
SRC_DEV=""
for cand in /dev/vtbd1p* /dev/vtbd1s* /dev/ada1p* /dev/ada1s*; do
    [ -e "$cand" ] || continue
    if fstyp "$cand" 2>/dev/null | grep -q ufs; then
        SRC_DEV="$cand"
        break
    fi
done
if [ -z "$SRC_DEV" ]; then
    echo "ERROR: Could not locate UFS root partition on /dev/vtbd1"
    gpart show vtbd1 2>&1 || true
    ls -la /dev/vtbd1* 2>&1 || true
    exit 1
fi
echo "Found UFS root partition: $SRC_DEV"

mkdir -p "$SRC_MNT" "$STAGE_DIR"
mount -o ro "$SRC_DEV" "$SRC_MNT"

echo "=== [07-export-iso 2/5] Copying system tree to ISO staging ==="
tar -cf - -C "$SRC_MNT" --exclude './tmp/*' --exclude './var/cache/pkg/*' --exclude './var/cache/nuageinit/*' --exclude './usr/obj/*' . | tar -xf - -C "$STAGE_DIR"
rm -f "$STAGE_DIR/firstboot"
umount "$SRC_MNT"

echo "=== [07-export-iso 3/5] Configuring Live CD fstab (ro root + tmpfs writable dirs) ==="
cat > "$STAGE_DIR/etc/fstab" << 'EOF'
# THZ-BSD Native Live ISO fstab
/dev/iso9660/THZ_BSD_LIVE  /      cd9660  ro              0 0
tmpfs                      /tmp   tmpfs   rw,mode=1777    0 0
tmpfs                      /var/run tmpfs rw,mode=0755    0 0
tmpfs                      /var/log tmpfs rw,mode=0755    0 0
tmpfs                      /var/tmp tmpfs rw,mode=1777    0 0
EOF

# Ensure kernel loads cd9660 + tmpfs
cat >> "$STAGE_DIR/boot/loader.conf" << 'EOF'
vfs.root.mountfrom="cd9660:/dev/iso9660/THZ_BSD_LIVE"
tmpfs_load="YES"
EOF

echo "=== [07-export-iso 4/5] Building EFI boot image & hybrid ISO with makefs ==="
EFI_IMG="/tmp/efiboot.img"
truncate -s 4M "$EFI_IMG"
MD_DEV="$(mdconfig -a -t vnode -f "$EFI_IMG")"
newfs_msdos -F 12 -m 0xf8 "/dev/$MD_DEV"
mkdir -p /mnt/efi
mount -t msdosfs "/dev/$MD_DEV" /mnt/efi
mkdir -p /mnt/efi/EFI/BOOT
cp "$STAGE_DIR/boot/loader.efi" /mnt/efi/EFI/BOOT/BOOTX64.EFI
umount /mnt/efi
mdconfig -d -u "$MD_DEV"

makefs -t cd9660 \
    -o rockridge \
    -o label=THZ_BSD_LIVE \
    -o bootimage="i386;$STAGE_DIR/boot/cdboot" \
    -o no-emul-boot \
    -o platformid=efi \
    -o bootimage="i386;$EFI_IMG" \
    -o no-emul-boot \
    "$OUT_ISO" "$STAGE_DIR"

echo "=== [07-export-iso 5/5] Writing ISO to output raw device /dev/vtbd2 ==="
if [ -e /dev/vtbd2 ]; then
    dd if="$OUT_ISO" of=/dev/vtbd2 bs=1M conv=sync
    sync
    echo "ISO written to /dev/vtbd2 successfully."
else
    echo "ERROR: Output device /dev/vtbd2 not attached."
    exit 1
fi
