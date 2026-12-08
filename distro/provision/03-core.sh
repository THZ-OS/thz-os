#!/bin/sh
# Stage 03-core: Base overlay, pkg bootstrap, core/forensics/Linuxulator packages, user 'thz'
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_LIST="$SCRIPT_DIR/core.txt"

echo "=== [03-core 1/4] Applying THZ-BSD overlay configurations ==="
if [ -f "$SCRIPT_DIR/overlay.tar" ]; then
    tar -xf "$SCRIPT_DIR/overlay.tar" -C /
fi
chmod +x /usr/local/bin/thz-linux /usr/local/sbin/thz-bootstrap-linux /usr/local/etc/rc.d/thz_gfx || true

echo "=== [03-core 2/4] Merging rc.conf.thz & loader.conf ==="
if [ -f /etc/rc.conf.thz ]; then
    MANAGED_KEYS="$(tr -d '\r' < /etc/rc.conf.thz | sed -n 's/^\([A-Za-z0-9_]*\)=.*/\1/p' | paste -sd '|' -)"
    if [ -f /etc/rc.conf ] && [ -n "$MANAGED_KEYS" ]; then
        grep -vE "^(${MANAGED_KEYS})=" /etc/rc.conf | tr -d '\r' > /etc/rc.conf.tmp || true
    else
        : > /etc/rc.conf.tmp
    fi
    tr -d '\r' < /etc/rc.conf.thz >> /etc/rc.conf.tmp
    mv /etc/rc.conf.tmp /etc/rc.conf
fi
sysrc firstboot_freebsd_update_enable="NO" || true

if [ -f /boot/loader.conf ]; then
    sed -i '' 's/console="comconsole,vidconsole"/console="vidconsole,comconsole"/g' /boot/loader.conf || true
    grep -q '^console=' /boot/loader.conf || echo 'console="vidconsole,comconsole"' >> /boot/loader.conf
else
    echo 'console="vidconsole,comconsole"' > /boot/loader.conf
fi

echo "=== [03-core 3/4] Bootstrapping pkg and installing core packages ==="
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

echo "=== [03-core 4/4] Creating user 'thz' & configuring Linuxulator ==="
if ! pw usershow thz >/dev/null 2>&1; then
    echo "thzbsd" | pw useradd thz -m -G wheel,video,operator -s /bin/sh -h 0
fi
echo "thzbsd" | pw usermod root -h 0

service linux start 2>/dev/null || {
    kldload linux_common || true
    kldload linux || true
    kldload linux64 || true
}
pkg install -y linux_base-rl9 || echo "[WARN] Skipping linux_base-rl9 (linux64.ko unavailable on current kernel)"
/usr/local/sbin/thz-bootstrap-linux || echo "[WARN] Offline or mirror unreachable; run 'thz-bootstrap-linux' later."

# Re-arm nuageinit for the next overlay stage (04-desktop)
touch /firstboot

echo "=== [03-core] Complete ==="
