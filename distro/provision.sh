#!/bin/sh
# THZ-BSD Native Provisioner — runs inside FreeBSD 15.1-RELEASE (amd64)
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_LIST="$SCRIPT_DIR/packages.txt"
OVERLAY_DIR="$SCRIPT_DIR/overlay"

echo "=== [1/6] Bootstrapping pkg and installing THZ-BSD packages ==="
ASSUME_ALWAYS_YES=yes pkg bootstrap -f || true
pkg update -f

PKGS=""
while IFS= read -r line; do
    clean="$(echo "$line" | sed 's/#.*//' | tr -d ' \t\r')"
    [ -n "$clean" ] && PKGS="$PKGS $clean"
done < "$PKG_LIST"

if [ -n "$PKGS" ]; then
    # shellcheck disable=SC2086
    pkg install -y $PKGS
fi

echo "=== [2/6] Applying THZ-BSD overlay configurations ==="
if [ -f "$SCRIPT_DIR/overlay.tar" ]; then
    tar -xf "$SCRIPT_DIR/overlay.tar" -C /
else
    cp -R "$OVERLAY_DIR/"* /
fi
chmod +x /usr/local/bin/thz-linux /usr/local/sbin/thz-bootstrap-linux

echo "=== [3/6] Merging rc.conf.thz & configuring Video console + LightDM ==="
while IFS= read -r kv; do
    [ -z "$kv" ] && continue
    sysrc "$kv"
done < /etc/rc.conf.thz
sysrc firstboot_freebsd_update_enable="NO" || true

# Prefer VGA/Video console as primary so QEMU/VirtualBox window shows boot & login
if [ -f /boot/loader.conf ]; then
    sed -i '' 's/console="comconsole,vidconsole"/console="vidconsole,comconsole"/g' /boot/loader.conf || true
    grep -q '^console=' /boot/loader.conf || echo 'console="vidconsole,comconsole"' >> /boot/loader.conf
else
    echo 'console="vidconsole,comconsole"' > /boot/loader.conf
fi

if [ -f /usr/local/etc/lightdm/lightdm.conf ]; then
    sed -i '' 's/^#greeter-session=.*/greeter-session=lightdm-gtk-greeter/' /usr/local/etc/lightdm/lightdm.conf || true
    sed -i '' 's/^#user-session=.*/user-session=mate/' /usr/local/etc/lightdm/lightdm.conf || true
fi

echo "=== [4/6] Creating default user 'thz' (password: thzbsd) ==="
if ! pw usershow thz >/dev/null 2>&1; then
    echo "thzbsd" | pw useradd thz -m -G wheel,video,operator -s /bin/sh -h 0
fi
echo "thzbsd" | pw usermod root -h 0

# Default Xsession / Wayland session launchers
cat > /home/thz/.xinitrc << 'EOF'
#!/bin/sh
setxkbmap -model abnt2 -layout br || true
exec mate-session
EOF
chown thz:thz /home/thz/.xinitrc
chmod +x /home/thz/.xinitrc

echo "=== [5/6] Enabling FreeBSD Linuxulator & Debian userland ==="
kldload linux || true
kldload linux64 || true
/usr/local/sbin/thz-bootstrap-linux || echo "[WARN] Offline or mirror unreachable; run 'thz-bootstrap-linux' later."

echo "=== [6/6] THZ-BSD Native provisioning complete! ==="
