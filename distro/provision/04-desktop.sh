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
pkg install -y arc-theme papirus-icon-theme librsvg2-rust noto-basic || true

echo "=== [04-desktop 2/3] Applying THZ-BSD Cyber Dark theme, LightDM & MATE defaults ==="
if [ -f /tmp/overlay.tar ]; then
    tar -xf /tmp/overlay.tar -C /
fi
for binfile in /usr/local/bin/thz-fetch /usr/local/bin/thz-linux /usr/local/sbin/thz-bootstrap-linux /usr/local/etc/rc.d/thz_gfx; do
    if [ -f "$binfile" ]; then
        tr -d '\r' < "$binfile" > "${binfile}.tmp" && mv "${binfile}.tmp" "$binfile"
        chmod +x "$binfile"
    fi
done

# Detect installed GTK/Icon themes with graceful fallback
GTK_THEME="Arc-Dark"
if [ ! -d /usr/local/share/themes/Arc-Dark ]; then
    GTK_THEME="BlackMATE"
fi
ICON_THEME="Papirus-Dark"
if [ ! -d /usr/local/share/icons/Papirus-Dark ]; then
    ICON_THEME="menta"
fi

SCHEMA_FILE="/usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override"
GREETER_CONF="/usr/local/etc/lightdm/lightdm-gtk-greeter.conf"
if [ "$GTK_THEME" != "Arc-Dark" ]; then
    sed -i '' "s/Arc-Dark/${GTK_THEME}/g" "$SCHEMA_FILE" "$GREETER_CONF" || true
fi
if [ "$ICON_THEME" != "Papirus-Dark" ]; then
    sed -i '' "s/Papirus-Dark/${ICON_THEME}/g" "$SCHEMA_FILE" "$GREETER_CONF" || true
fi
glib-compile-schemas /usr/local/share/glib-2.0/schemas || true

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

cat > /home/thz/.shrc << 'EOF'
# THZ-BSD Cyber Dark interactive shell config
export PS1='\[\033[1;36m\]\u@\h\[\033[0m\]:\[\033[1;34m\]\w\[\033[0m\] \$ '
alias ll='ls -laG'
alias la='ls -AG'
if [ -t 1 ] && command -v thz-fetch >/dev/null 2>&1; then
    thz-fetch
fi
EOF
if ! grep -q 'ENV=' /home/thz/.profile 2>/dev/null; then
    printf '\nexport ENV="$HOME/.shrc"\n' >> /home/thz/.profile
fi
chown thz:thz /home/thz/.shrc /home/thz/.profile

echo "=== [04-desktop 3/3] Cleaning pkg cache to slim final image ==="
pkg clean -a -y || true

# Re-arm nuageinit for the next overlay stage (05-verify)
touch /firstboot

echo "=== [04-desktop] Complete ==="
