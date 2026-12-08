#!/bin/sh
# Stage 05-verify: Automated GUI & LightDM verification inside guest
set -eu
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin"

LOG_OUT="/tmp/thz-verify.log"
: > "$LOG_OUT"

log() {
    echo "$*" | tee -a "$LOG_OUT"
}

log "=== THZ-BSD Native Verification Started: $(date) ==="
log "Boot method: $(sysctl -n machdep.bootmethod 2>/dev/null || echo unknown)"

# Ensure /etc/rc.conf has clean values from /etc/rc.conf.thz (strip any prior YESYES corruption)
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

# nuageinit runs before dbus/seatd/lightdm in FreeBSD rcorder; start them explicitly for verification
pgrep -x dbus-daemon >/dev/null 2>&1 || service dbus start >> "$LOG_OUT" 2>&1 || true
pgrep -x seatd >/dev/null 2>&1 || service seatd start >> "$LOG_OUT" 2>&1 || true
service thz_gfx start >> "$LOG_OUT" 2>&1 || true
if ! pgrep -x lightdm >/dev/null 2>&1; then
    log "Starting lightdm service for verification..."
    service lightdm start >> "$LOG_OUT" 2>&1 || true
fi

# Wait up to 45s for LightDM + Xorg + Greeter to come up
WAIT=0
PASS=0
while [ "$WAIT" -lt 45 ]; do
    DBUS_OK=0
    SEATD_OK=0
    LIGHTDM_OK=0
    XORG_OK=0
    GREETER_OK=0

    pgrep -x dbus-daemon >/dev/null 2>&1 && DBUS_OK=1
    pgrep -x seatd >/dev/null 2>&1 && SEATD_OK=1
    pgrep -x lightdm >/dev/null 2>&1 && LIGHTDM_OK=1
    pgrep -x Xorg >/dev/null 2>&1 && XORG_OK=1
    pgrep -f lightdm-gtk-greeter >/dev/null 2>&1 && GREETER_OK=1

    if [ "$DBUS_OK" -eq 1 ] && [ "$SEATD_OK" -eq 1 ] && [ "$LIGHTDM_OK" -eq 1 ] && [ "$XORG_OK" -eq 1 ] && [ "$GREETER_OK" -eq 1 ]; then
        PASS=1
        break
    fi
    sleep 3
    WAIT=$((WAIT + 3))
done

log "Checks after ${WAIT}s: dbus=$DBUS_OK seatd=$SEATD_OK lightdm=$LIGHTDM_OK Xorg=$XORG_OK greeter=$GREETER_OK"
if [ -f /usr/local/etc/X11/xorg.conf.d/10-thz-video.conf ]; then
    log "--- 10-thz-video.conf ---"
    cat /usr/local/etc/X11/xorg.conf.d/10-thz-video.conf >> "$LOG_OUT"
fi

if [ "$PASS" -eq 1 ]; then
    # Seal image before export: prevent nuageinit from re-running cached runcmd on user boot
    rm -f /firstboot /tmp/03-core.sh /tmp/04-desktop.sh /tmp/05-verify.sh /tmp/core.txt /tmp/desktop.txt /tmp/overlay.tar
    rm -rf /var/cache/nuageinit
    sysrc nuageinit_enable="NO" || true
    log "Image sealed (nuageinit disabled, /firstboot and cache cleared)."
    log "THZ_VERIFY_PASS"
else
    log "THZ_VERIFY_FAIL"
    log "--- ps aux ---"
    ps aux >> "$LOG_OUT" 2>&1 || true
    if [ -f /var/log/lightdm/lightdm.log ]; then
        log "--- /var/log/lightdm/lightdm.log ---"
        tail -n 60 /var/log/lightdm/lightdm.log >> "$LOG_OUT" 2>&1 || true
    fi
    if [ -f /var/log/Xorg.0.log ]; then
        log "--- /var/log/Xorg.0.log ---"
        tail -n 60 /var/log/Xorg.0.log >> "$LOG_OUT" 2>&1 || true
    fi
fi

# Print summary log once (runcmd already redirects stdout to /dev/ttyu0)
cat "$LOG_OUT"
