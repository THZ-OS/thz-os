#!/bin/sh
# Stage 04-desktop: Install Xorg, Wayland, LightDM, MATE, Fluxbox, LibreOffice, fonts & Cyber Dark branding
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_LIST="$SCRIPT_DIR/desktop.txt"

echo "=== [04-desktop 1/4] Applying latest overlay, bootloader & fast-boot rc.conf ==="
if [ -f "$SCRIPT_DIR/overlay.tar" ]; then
    tar -xf "$SCRIPT_DIR/overlay.tar" -C /
fi
chmod +x /usr/local/bin/thz-linux /usr/local/bin/thz-fetch /usr/local/bin/thz-update /usr/local/bin/thz-update-notifier /usr/local/bin/thz-installer-gui /usr/local/sbin/thz-bootstrap-linux /usr/local/sbin/thz-install-core /usr/local/sbin/thz-installer /usr/local/etc/rc.d/thz_gfx || true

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
if [ -f /boot/loader.conf.thz ]; then
    cp /boot/loader.conf.thz /boot/loader.conf
fi

echo "=== [04-desktop 2/4] Installing desktop, display manager & Cyber Dark theme packages ==="
pkg update -r FreeBSD-ports

PKGS=""
while IFS= read -r line; do
    clean="$(echo "$line" | sed 's/#.*//' | tr -d ' \t\r')"
    [ -n "$clean" ] && PKGS="$PKGS $clean"
done < "$PKG_LIST"

if [ -n "$PKGS" ]; then
    # shellcheck disable=SC2086
    pkg install -y -r FreeBSD-ports $PKGS
fi
pkg install -y -r FreeBSD-ports gtk-arc-themes papirus-icon-theme noto-basic sudo libnotify || true
pkg install -y -r FreeBSD-ports py311-gobject3 || pkg install -y -r FreeBSD-ports py312-gobject3 || true
mkdir -p /usr/local/etc/sudoers.d
echo "%wheel ALL=(ALL:ALL) ALL" > /usr/local/etc/sudoers.d/wheel
chmod 0440 /usr/local/etc/sudoers.d/wheel

echo "=== [04-desktop 3/4] Configuring LightDM, GSettings Cyber Dark & MATE Terminal ==="
GTK_THEME="Arc-Dark"
if [ ! -d /usr/local/share/themes/Arc-Dark ]; then
    GTK_THEME="BlackMATE"
fi
ICON_THEME="Papirus-Dark"
if [ ! -d /usr/local/share/icons/Papirus-Dark ]; then
    ICON_THEME="mate"
fi

if [ -f /usr/local/etc/lightdm/lightdm-gtk-greeter.conf ]; then
    sed -i '' "s/^theme-name=.*/theme-name=${GTK_THEME}/" /usr/local/etc/lightdm/lightdm-gtk-greeter.conf || true
    sed -i '' "s/^icon-theme-name=.*/icon-theme-name=${ICON_THEME}/" /usr/local/etc/lightdm/lightdm-gtk-greeter.conf || true
fi

if [ -f /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override ]; then
    sed -i '' "s/gtk-theme=.*/gtk-theme='${GTK_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
    sed -i '' "s/icon-theme=.*/icon-theme='${ICON_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
    sed -i '' "s/^theme=.*/theme='${GTK_THEME}'/" /usr/local/share/glib-2.0/schemas/99_thz-bsd.gschema.override || true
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

# Configure MATE Terminal Cyber Dark profile for user 'thz'
su -m thz -c 'dbus-launch sh -c "
    P=/org/mate/terminal/profiles/default/
    gsettings set org.mate.terminal.profile:\$P use-theme-colors false
    gsettings set org.mate.terminal.profile:\$P background-color \"#0d1117\"
    gsettings set org.mate.terminal.profile:\$P foreground-color \"#e6edf3\"
    gsettings set org.mate.terminal.profile:\$P bold-color \"#38bdf8\"
    gsettings set org.mate.terminal.profile:\$P bold-color-same-as-fg false
    gsettings set org.mate.terminal.profile:\$P use-system-font false
    gsettings set org.mate.terminal.profile:\$P font \"DejaVu Sans Mono 11\"
    gsettings set org.mate.terminal.profile:\$P scrollbar-position \"hidden\"
"' || true

# Interactive shell prompt (cyan) + automatic thz-fetch banner
cat > /home/thz/.shrc << 'EOF'
export ENV="$HOME/.shrc"
PS1="\[\033[1;36m\]\u@\h\[\033[0m\]:\[\033[0;37m\]\w\[\033[1;36m\] \$ \[\033[0m\]"
case "$-" in
    *i*) command -v thz-fetch >/dev/null 2>&1 && thz-fetch ;;
esac
EOF
cat > /home/thz/.profile << 'EOF'
export ENV="$HOME/.shrc"
[ -f "$HOME/.shrc" ] && . "$HOME/.shrc"
EOF
chown thz:thz /home/thz/.shrc /home/thz/.profile

echo "=== [04-desktop 4/4] Cleaning pkg cache & re-arming nuageinit for 05-verify ==="
pkg clean -a -y || true
touch /firstboot

echo "=== [04-desktop] Complete ==="
