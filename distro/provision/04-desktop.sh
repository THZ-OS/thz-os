#!/bin/sh
# Stage 04-desktop: Install Xorg, Wayland, LightDM, MATE, Fluxbox, LibreOffice & fonts
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_LIST="$SCRIPT_DIR/desktop.txt"

echo "=== [04-desktop 1/3] Installing desktop & display manager packages ==="
pkg update

PKGS=""
while IFS= read -r line; do
    clean="$(echo "$line" | sed 's/#.*//' | tr -d ' \t\r')"
    [ -n "$clean" ] && PKGS="$PKGS $clean"
done < "$PKG_LIST"

if [ -n "$PKGS" ]; then
    # shellcheck disable=SC2086
    pkg install -y $PKGS
fi
pkg install -y noto-basic || true

echo "=== [04-desktop 2/3] Configuring LightDM & MATE session ==="
if [ -f /usr/local/etc/lightdm/lightdm.conf ]; then
    sed -i '' 's/^#greeter-session=.*/greeter-session=lightdm-gtk-greeter/' /usr/local/etc/lightdm/lightdm.conf || true
    sed -i '' 's/^#user-session=.*/user-session=mate/' /usr/local/etc/lightdm/lightdm.conf || true
fi

cat > /home/thz/.xinitrc << 'EOF'
#!/bin/sh
setxkbmap -model abnt2 -layout br || true
exec mate-session
EOF
chown thz:thz /home/thz/.xinitrc
chmod +x /home/thz/.xinitrc

echo "=== [04-desktop 3/3] Cleaning pkg cache to slim final image ==="
pkg clean -a -y || true

# Re-arm nuageinit for the next overlay stage (05-verify)
touch /firstboot

echo "=== [04-desktop] Complete ==="
