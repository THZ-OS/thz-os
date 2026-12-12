#!/bin/sh
# Stage 02-rootfs: Extract Chimera Linux ROOTFS, install packages via apk, apply Cyber Dark overlay & enable dinit services
set -eu

ROOTFS_TAR="$1"
WORK_ROOT="$2"
CORE_LIST="$3"
DESK_LIST="$4"
OVERLAY_TAR="$5"
OUT_TAR="$6"

echo "=== [02-rootfs 1/5] Extracting Chimera Linux ROOTFS ==="
rm -rf "$WORK_ROOT"
mkdir -p "$WORK_ROOT"
tar --warning=no-unknown-keyword -xzpf "$ROOTFS_TAR" -C "$WORK_ROOT"

cp /etc/resolv.conf "$WORK_ROOT/etc/resolv.conf"
mount --bind /dev "$WORK_ROOT/dev"
mount --bind /proc "$WORK_ROOT/proc"
mount --bind /sys "$WORK_ROOT/sys"

cleanup() {
    umount "$WORK_ROOT/sys" 2>/dev/null || true
    umount "$WORK_ROOT/proc" 2>/dev/null || true
    umount "$WORK_ROOT/dev" 2>/dev/null || true
}
trap cleanup EXIT

echo "=== [02-rootfs 2/5] Upgrading base & enabling chimera-repo-user via apk ==="
chroot "$WORK_ROOT" /bin/sh -c "apk update && apk upgrade && apk add chimera-repo-user && apk update"

CORE_PKGS=""
while IFS= read -r line; do
    clean="$(echo "$line" | sed 's/#.*//' | tr -d ' \t\r')"
    [ -n "$clean" ] && CORE_PKGS="$CORE_PKGS $clean"
done < "$CORE_LIST"

DESK_PKGS=""
while IFS= read -r line; do
    clean="$(echo "$line" | sed 's/#.*//' | tr -d ' \t\r')"
    [ -n "$clean" ] && DESK_PKGS="$DESK_PKGS $clean"
done < "$DESK_LIST"

echo "=== [02-rootfs 2b/5] Installing core & desktop packages ==="
chroot "$WORK_ROOT" /bin/sh -c "apk add $CORE_PKGS $DESK_PKGS"
chroot "$WORK_ROOT" /bin/sh -c "apk add arc-theme || true"

echo "=== [02-rootfs 3/5] Applying THZ-OS Cyber Dark overlay ==="
tar -xf "$OVERLAY_TAR" -C "$WORK_ROOT"

echo "=== [02-rootfs 3b/5] Stripping CR (CRLF) from overlay text files ==="
# Checkouts Windows (autocrlf) podem deixar CRLF no overlay. O /bin/sh da
# Chimera aborta ao falhar o "." em ~/.profile (".shrc\r: No such file"),
# o que mata a sessao SDDM/XFCE antes do startxfce4 (tela pisca e volta
# ao greeter, sem erro). LF e obrigatorio em todo texto do guest.
find "$WORK_ROOT/etc/sddm.conf.d" "$WORK_ROOT/etc/skel" "$WORK_ROOT/etc/default" \
     "$WORK_ROOT/usr/local/bin" "$WORK_ROOT/usr/local/sbin" \
     "$WORK_ROOT/usr/local/share/applications" \
     -type f -exec sed -i 's/\r$//' {} +
for ovf in "$WORK_ROOT/etc/doas.conf" "$WORK_ROOT/etc/hostname" "$WORK_ROOT/etc/motd" "$WORK_ROOT/etc/os-release"; do
    [ -f "$ovf" ] && sed -i 's/\r$//' "$ovf"
done
CR="$(printf '\r')"
for critical in "$WORK_ROOT/etc/skel/.profile" "$WORK_ROOT/etc/skel/.shrc" "$WORK_ROOT/etc/sddm.conf.d/10-thz-os.conf"; do
    if grep -q "$CR" "$critical" 2>/dev/null; then
        echo "ERROR: CR/CRLF still present in $critical (would break the SDDM session)" >&2
        exit 1
    fi
done
chmod +x \
    "$WORK_ROOT/etc/skel/.xinitrc" \
    "$WORK_ROOT/usr/local/bin/thz-fetch" \
    "$WORK_ROOT/usr/local/bin/thz-update" \
    "$WORK_ROOT/usr/local/bin/thz-installer-gui" \
    "$WORK_ROOT/usr/local/sbin/thz-install-core" \
    "$WORK_ROOT/usr/local/sbin/thz-installer" || true
chmod 0400 "$WORK_ROOT/etc/doas.conf" || true
if [ -f "$WORK_ROOT/etc/default/grub.thz" ]; then
    mkdir -p "$WORK_ROOT/etc/default"
    cp "$WORK_ROOT/etc/default/grub.thz" "$WORK_ROOT/etc/default/grub"
fi

echo "=== [02-rootfs 4/5] Creating user 'thz' & enabling dinit services ==="
THZ_PASS_HASH="$(openssl passwd -6 'thzbsd')"
export THZ_PASS_HASH
chroot "$WORK_ROOT" /bin/sh -c '
    set -eu
    if ! id thz >/dev/null 2>&1; then
        useradd -m -G wheel,video,audio,plugdev -s /bin/sh thz
    fi
    usermod -p "$THZ_PASS_HASH" thz
    usermod -p "$THZ_PASS_HASH" root
    cp -a /etc/skel/. /home/thz/
    cp -a /etc/skel/.xinitrc /root/.xinitrc
    chown -R thz:thz /home/thz
    rm -f /usr/share/wayland-sessions/plasma.desktop /usr/share/wayland-sessions/xfce-wayland.desktop

    for svc in dbus elogind networkmanager chrony sshd sddm; do
        dinitctl -o enable "$svc" 2>/dev/null || true
    done
    update-initramfs -c -k all || true
    apk cache clean || true
'
if ! grep -q '^thz:\$6\$' "$WORK_ROOT/etc/shadow" || ! grep -q '^root:\$6\$' "$WORK_ROOT/etc/shadow"; then
    echo "ERROR: Password hash was not written to /etc/shadow for thz/root" >&2
    exit 1
fi

echo "=== [02-rootfs 5/5] Packing provisioned rootfs tarball ==="
cleanup
trap - EXIT
tar -cpf "$OUT_TAR" -C "$WORK_ROOT" .
rm -rf "$WORK_ROOT"
echo "=== [02-rootfs] Complete: $OUT_TAR ==="
