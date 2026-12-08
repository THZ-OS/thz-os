#!/bin/sh
# Stage 04-desktop: Install Xorg, Wayland, LightDM, MATE, Fluxbox, LibreOffice, Cyber Dark branding & fast-boot
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_LIST="$SCRIPT_DIR/desktop.txt"

echo "=== [04-desktop 1/4] Applying latest THZ-BSD overlay & fast-boot configs ==="
if [ -f "$SCRIPT_DIR/overlay.tar" ]; then
    tar -xf "$SCRIPT_DIR/overlay.tar" -C /
fi
chmod +x /usr/local/bin/thz-linux /usr/local/sbin/thz-bootstrap-linux /usr/local/bin/thz-fetch /usr/local/etc/rc.d/thz_gfx || true

while IFS= read -r kv; do
    clean_kv="$(echo "$kv" | tr -d '\r')"
    [ -z "$clean_kv" ] && continue
    sysrc "$clean_kv"
done < /etc/rc.conf.thz

if [ -f /boot/loader.conf.thz ]; then
    cp /boot/loader.conf.thz /boot/loader.conf
fi

echo "=== [04-desktop 2/4] Installing desktop & theme packages ==="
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
pkg install -y noto-basic gtk-arc-themes papirus-icon-theme || true

echo "=== [04-desktop 3/4] Configuring LightDM, MATE Cyber Dark & terminal banner ==="
GTK_THEME="BlackMATE"
[ -d /usr/local/share/themes/Arc-Dark ] && GTK_THEME="Arc-Dark"

ICON_THEME="mate"
[ -d /usr/local/share/icons/Papirus-Dark ] && ICON_THEME="Papirus-Dark"

if [ -f /usr/local/etc/lightdm/lightdm.conf ]; then
    sed -i '' 's/^#greeter-session=.*/greeter-session=lightdm-gtk-greeter/' /usr/local/etc/lightdm/lightdm.conf || true
    sed -i '' 's/^#user-session=.*/user-session=mate/' /usr/local/etc/lightdm/lightdm.conf || true
fi

if [ -f /usr/local/etc/lightdm/lightdm-gtk-greeter.conf ]; then
    sed -i '' "s/^theme-name=.*/theme-name=${GTK_THEME}/" /usr/local/etc/lightdm/lightdm-gtk-greeter.conf || true
    sed -i '' "s/^icon-theme-name=.*/icon-theme-name=${ICON_THEME}/" /usr/local/etc/lightdm/lightdm-gtk-greeter.conf || true
fi

if [ -f /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override ]; then
    sed -i '' "s/gtk-theme='Arc-Dark'/gtk-theme='${GTK_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
    sed -i '' "s/theme='Arc-Dark'/theme='${GTK_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
    sed -i '' "s/icon-theme='Papirus-Dark'/icon-theme='${ICON_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
    glib-compile-schemas /usr/local/share/glib-2.0/schemas || true
fi

cat > /home/thz/.xinitrc << 'EOF'
#!/bin/sh
setxkbmap -model abnt2 -layout br || true
exec mate-session
EOF

cat > /home/thz/.shrc << 'EOF'
# THZ-BSD Cyber Dark interactive shell
PS1='\[\033[1;36m\]\u@thz-bsd\[\033[0m\]:\[\033[1;34m\]\w\[\033[0m\]\$ '
case "$-" in
    *i*) command -v thz-fetch >/dev/null 2>&1 && thz-fetch ;;
esac
EOF

cat > /home/thz/.profile << 'EOF'
export ENV="$HOME/.shrc"
export LANG="en_US.UTF-8"
EOF

chown thz:thz /home/thz/.xinitrc /home/thz/.shrc /home/thz/.profile
chmod +x /home/thz/.xinitrc

echo "=== [04-desktop 4/4] Cleaning pkg cache & arming verification ==="
pkg clean -a -y || true
touch /firstboot

echo "=== [04-desktop] Complete ==="
