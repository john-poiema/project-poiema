#!/usr/bin/env bash
# Build script for the Project Poiema Live + Installable ISO container layer.
# Runs strictly inside iso/Containerfile — never during the base OS build.

set -euox pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

IMAGE_REF="${IMAGE_REF:-ghcr.io/john-poiema/project-poiema}"
IMAGE_TAG="${IMAGE_TAG:-latest}"
OFFLINE_PAYLOAD="${OFFLINE_PAYLOAD:-false}"

if [[ "${OFFLINE_PAYLOAD}" == "true" ]]; then
  INSTALL_TRANSPORT="containers-storage"
else
  INSTALL_TRANSPORT="registry"
fi

# Ensure target of /root symlink exists inside container build
mkdir -p "$(realpath /root)"

# ---------------------------------------------------------------------------
# 1. Install Live Boot, UEFI, and Anaconda GUI Installer packages
# ---------------------------------------------------------------------------
dnf install -y \
  dracut-live \
  shim-x64 \
  grub2-efi-x64 \
  grub2-efi-x64-cdboot \
  xorriso \
  isomd5sum \
  jq \
  firefox \
  anaconda-live \
  libblockdev-btrfs \
  libblockdev-lvm \
  libblockdev-dm

# Ensure Anaconda WebUI is installed if packaged separately from anaconda-live
dnf install -y anaconda-webui || true

# Required by Anaconda WebUI on ostree/bootc systems
mkdir -p /var/lib/rpm-state

# Optionally embed the clean OS image for fully offline installs
if [[ "${OFFLINE_PAYLOAD}" == "true" ]]; then
  podman pull "${IMAGE_REF}:${IMAGE_TAG}"
fi

# ---------------------------------------------------------------------------
# 2. Verify single kernel and rebuild initramfs with live boot modules
# ---------------------------------------------------------------------------
assert_single_kernel() {
  mapfile -t kernels < <(find /usr/lib/modules -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
  if [[ "${#kernels[@]}" -ne 1 ]]; then
    echo "ERROR: Expected exactly 1 kernel in /usr/lib/modules, found ${#kernels[@]}: ${kernels[*]:-none}" >&2
    exit 1
  fi
  KERNEL_VERSION="${kernels[0]}"
}

assert_single_kernel

DRACUT_NO_XATTR=1 dracut \
  --no-hostonly \
  --kver "${KERNEL_VERSION}" \
  --zstd \
  --reproducible \
  --force \
  -v \
  --add "ostree dmsquash-live dmsquash-live-autooverlay pollcdrom" \
  "/usr/lib/modules/${KERNEL_VERSION}/initramfs.img"

# ---------------------------------------------------------------------------
# 3. Stage UEFI bootloaders for Container-native ISO contract v0.1.0
# ---------------------------------------------------------------------------
mkdir -p /boot/efi/EFI/fedora /boot/efi/EFI/BOOT
shopt -s nullglob
for dir in /usr/lib/efi/shim/*/EFI/fedora; do
  cp -av "${dir}/." /boot/efi/EFI/fedora/
done
for dir in /usr/lib/efi/shim/*/EFI/BOOT; do
  cp -av "${dir}/." /boot/efi/EFI/BOOT/
done
for dir in /usr/lib/efi/grub2/*/EFI/fedora; do
  cp -av "${dir}/." /boot/efi/EFI/fedora/
done
shopt -u nullglob

# Removable-media fallback so USB sticks boot cleanly without NVRAM entries
if [[ -f /boot/efi/EFI/fedora/grubx64.efi ]]; then
  cp -av /boot/efi/EFI/fedora/grubx64.efi /boot/efi/EFI/BOOT/fbx64.efi
fi

for required_efi in /boot/efi/EFI/fedora/shimx64.efi /boot/efi/EFI/fedora/gcdx64.efi; do
  if [[ ! -f "${required_efi}" ]]; then
    echo "ERROR: Missing required UEFI binary: ${required_efi}" >&2
    ls -laR /boot/efi/EFI
    exit 1
  fi
done

# ---------------------------------------------------------------------------
# 4. Configure Live /var/tmp tmpfs mount and ISO bootloader manifest
# ---------------------------------------------------------------------------
# On a live ISO, / is an overlayfs whose upperdir lives on a small tmpfs under
# /run. Anaconda's ostree/bootc extraction needs substantial scratch space in
# /var/tmp, so mount a 50%-of-RAM tmpfs directly at /var/tmp.
rm -rf /var/tmp
mkdir -p /var/tmp
chmod 1777 /var/tmp
cat > /etc/systemd/system/var-tmp.mount <<'EOF'
[Unit]
Description=Larger tmpfs for /var/tmp on Project Poiema Live ISO

[Mount]
What=tmpfs
Where=/var/tmp
Type=tmpfs
Options=size=50%%,nr_inodes=1m,mode=1777

[Install]
WantedBy=local-fs.target
EOF
systemctl enable var-tmp.mount

# Replace ostree's /mnt -> var/mnt symlink with a real directory on the live ISO.
# Fedora 45's systemd-tmpfiles (v262) canonicalizes `--root=/mnt/sysroot` to
# `/var/mnt/sysroot` and then aborts with exit code 73 ("Path '/mnt/sysroot/var/home'
# is not under root '/var/mnt/sysroot', refusing SELinux label fix", RHBZ #2590518 /
# ublue-os/bluefin#5276). This only touches the live ISO rootfs; the installed bootc
# OS image retains standard ostree /mnt -> var/mnt.
if [[ -L /mnt ]]; then
  rm -f /mnt
fi
mkdir -p /mnt
chmod 0755 /mnt

mkdir -p /usr/lib/bootc-image-builder
cp "${SCRIPT_DIR}/iso.yaml" /usr/lib/bootc-image-builder/iso.yaml

# Record live ISO metadata for poiema-live-welcome
cat > /etc/poiema-live-iso.env <<EOF
POIEMA_LIVE_IMAGE_REF=${IMAGE_REF}
POIEMA_LIVE_IMAGE_TAG=${IMAGE_TAG}
POIEMA_LIVE_OFFLINE_PAYLOAD=${OFFLINE_PAYLOAD}
POIEMA_LIVE_INSTALL_TRANSPORT=${INSTALL_TRANSPORT}
EOF

# ---------------------------------------------------------------------------
# 5. Configure Anaconda profile, kickstart, and branding
# ---------------------------------------------------------------------------
mkdir -p /etc/anaconda/profile.d /usr/share/anaconda/post-scripts
cp "${SCRIPT_DIR}/anaconda/profile.d/poiema.conf" /etc/anaconda/profile.d/poiema.conf

render_template() {
  local src="$1"
  local dst="$2"
  sed \
    -e "s|__IMAGE_REF__|${IMAGE_REF}|g" \
    -e "s|__IMAGE_TAG__|${IMAGE_TAG}|g" \
    -e "s|__INSTALL_TRANSPORT__|${INSTALL_TRANSPORT}|g" \
    "${src}" > "${dst}"
}

render_template \
  "${SCRIPT_DIR}/anaconda/post-scripts/poiema-bootc-switch.ks.tmpl" \
  /usr/share/anaconda/post-scripts/poiema-bootc-switch.ks

cp "${SCRIPT_DIR}/anaconda/post-scripts/poiema-btrfs-zstd.ks" \
  /usr/share/anaconda/post-scripts/poiema-btrfs-zstd.ks

# Append (never overwrite) anaconda-live's base interactive-defaults.ks so
# upstream liveinst integration stays intact.
touch /usr/share/anaconda/interactive-defaults.ks
{
  printf '\n'
  sed \
    -e "s|__IMAGE_REF__|${IMAGE_REF}|g" \
    -e "s|__IMAGE_TAG__|${IMAGE_TAG}|g" \
    -e "s|__INSTALL_TRANSPORT__|${INSTALL_TRANSPORT}|g" \
    "${SCRIPT_DIR}/anaconda/interactive-defaults.ks.tmpl"
} >> /usr/share/anaconda/interactive-defaults.ks

# Install dedicated Project Poiema installer icons (64-512px PNGs matching poiema-home / poiema-welcome)
if [[ -d "${SCRIPT_DIR}/live-welcome/icons" ]]; then
  cp -a "${SCRIPT_DIR}/live-welcome/icons/." /usr/share/icons/hicolor/
fi

# Brand Anaconda installer SVG icon with dedicated Project Poiema installer vector icon
INSTALLER_SVG="${SCRIPT_DIR}/live-welcome/poiema-install.svg"
if [[ ! -f "${INSTALLER_SVG}" ]]; then
  INSTALLER_SVG="/usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg"
fi
if [[ -f "${INSTALLER_SVG}" ]]; then
  for target_icon in \
    /usr/share/icons/hicolor/48x48/apps/org.fedoraproject.AnacondaInstaller.svg \
    /usr/share/icons/hicolor/scalable/apps/org.fedoraproject.AnacondaInstaller.svg; do
    mkdir -p "$(dirname "${target_icon}")"
    cp "${INSTALLER_SVG}" "${target_icon}"
  done
fi

# ---------------------------------------------------------------------------
# 6. Install Poiema Live Welcome & "Install Project Poiema" launcher
# ---------------------------------------------------------------------------
cp "${SCRIPT_DIR}/live-welcome/poiema-live-welcome" /usr/bin/poiema-live-welcome
chmod 0755 /usr/bin/poiema-live-welcome

cp "${SCRIPT_DIR}/live-welcome/poiema-install.desktop" \
  /usr/share/applications/poiema-install.desktop

mkdir -p /etc/xdg/autostart
cp "${SCRIPT_DIR}/live-welcome/poiema-live-welcome.desktop" \
  /etc/xdg/autostart/poiema-live-welcome.desktop

# Register a matching app_id desktop entry in /usr/share/applications so COSMIC
# docks/panels (Horizon, Breeze, Ember) resolve the running Live Welcome window
# to the poiema-welcome icon instead of a generic fallback icon.
cat > /usr/share/applications/org.projectpoiema.LiveWelcome.desktop <<'EOF'
[Desktop Entry]
Type=Application
Name=Welcome to Project Poiema
Comment=Try Project Poiema safely or launch the guided installer
Exec=/usr/bin/poiema-live-welcome
Icon=poiema-welcome
Terminal=false
NoDisplay=true
StartupNotify=true
StartupWMClass=org.projectpoiema.LiveWelcome
EOF

# Hide duplicate stock liveinst launcher so users see one friendly "Install Project Poiema"
for stock_desktop in \
  /usr/share/applications/liveinst.desktop \
  /usr/share/applications/anaconda.desktop; do
  if [[ -f "${stock_desktop}" ]]; then
    if grep -q '^NoDisplay=' "${stock_desktop}"; then
      sed -i 's/^NoDisplay=.*/NoDisplay=true/' "${stock_desktop}"
    else
      echo 'NoDisplay=true' >> "${stock_desktop}"
    fi
  fi
done

update-desktop-database /usr/share/applications || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor || true

# ---------------------------------------------------------------------------
# 7. Configure Live-only user, polkit, favorites, and COSMIC autologin
# ---------------------------------------------------------------------------
# Replace post-install welcome autostart with live-session welcome
rm -f /etc/skel/.config/autostart/poiema-welcome.desktop

# Pin "Install Project Poiema" first in the live session's COSMIC favorites
# (Files, Settings, and Get Apps all live inside Poiema Home).
mkdir -p /etc/skel/.config/cosmic/com.system76.CosmicAppList/v1
cat > /etc/skel/.config/cosmic/com.system76.CosmicAppList/v1/favorites <<'EOF'
[
    "poiema-install",
    "poiema-home",
    "org.mozilla.firefox",
]
EOF

# Create passwordless liveuser isolated strictly to the live ISO
if ! id -u liveuser >/dev/null 2>&1; then
  useradd -m -G wheel -c "Project Poiema Live" -s /bin/bash liveuser
fi
passwd -d liveuser

echo "liveuser ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/liveuser
chmod 0440 /etc/sudoers.d/liveuser

# Allow liveuser to launch liveinst / pkexec without a password dialog
mkdir -p /etc/polkit-1/rules.d
cat > /etc/polkit-1/rules.d/49-poiema-liveinst.rules <<'EOF'
polkit.addRule(function(action, subject) {
    if (subject.user === "liveuser" && subject.isInGroup("wheel")) {
        return polkit.Result.YES;
    }
});
EOF

# Sync updated /etc/skel into /home/liveuser
cp -a /etc/skel/. /home/liveuser/
rm -f /home/liveuser/.config/autostart/poiema-welcome.desktop
chown -R liveuser:liveuser /home/liveuser

# Configure greetd autologin into COSMIC session for liveuser.
# Fedora's cosmic-greeter.service passes --config /etc/greetd/cosmic-greeter.toml
# (it ignores /etc/greetd/config.toml), and COSMIC expects `start-cosmic` so the
# Wayland environment and XDG session variables are initialized properly.
if ! command -v start-cosmic >/dev/null 2>&1; then
  echo "ERROR: start-cosmic binary not found in live ISO image" >&2
  exit 1
fi

GREETER_CFG="/etc/greetd/cosmic-greeter.toml"
mkdir -p /etc/greetd
if [[ ! -f "${GREETER_CFG}" ]]; then
  cat > "${GREETER_CFG}" <<'EOF'
[terminal]
vt = 1

[general]
service = "cosmic-greeter"

[default_session]
command = "cosmic-greeter-start"
user = "cosmic-greeter"
EOF
fi

python3 - "${GREETER_CFG}" <<'PYEOF'
from pathlib import Path
import re
import sys

cfg_path = Path(sys.argv[1])
text = cfg_path.read_text(encoding="utf-8")
# Strip any pre-existing [initial_session] block while preserving [terminal], [general], and [default_session].
text = re.sub(r"(?ms)^\[initial_session\]\n.*?(?=^\[|\Z)", "", text).rstrip() + "\n\n"
text += (
    "[initial_session]\n"
    'command = "start-cosmic"\n'
    'user = "liveuser"\n'
)
cfg_path.write_text(text, encoding="utf-8")
PYEOF

echo "--- Resulting ${GREETER_CFG} ---"
cat "${GREETER_CFG}"

systemctl set-default graphical.target
systemctl enable cosmic-greeter.service || systemctl enable greetd.service
if systemctl list-unit-files cosmic-greeter-daemon.service >/dev/null 2>&1; then
  systemctl enable cosmic-greeter-daemon.service || true
fi

# Fedora 45 uses kmscon on virtual terminals, which can race with cosmic-greeter/cosmic-comp
# for /dev/dri/card* DRM master on tty1 (Red Hat Bugzilla #2531653 / #2549227).
systemctl mask kmsconvt@tty1.service || true

# Ensure live desktop & COSMIC 1.12 per-mode wallpaper configs point to real bundled wallpapers
# and are writable by liveuser (avoids cosmic-bg#159 unresponsive wallpaper selection).
if [[ -f /usr/share/backgrounds/poiema/8cec96f2.jpeg ]]; then
  DAY_WP="/usr/share/backgrounds/poiema/8cec96f2.jpeg"
  DARK_WP="/usr/share/backgrounds/poiema/9e0da3dc.jpeg"
  [[ -f "${DARK_WP}" ]] || DARK_WP="${DAY_WP}"

  for base_home in /etc/skel /home/liveuser; do
    for mode_pair in \
      "com.system76.CosmicBackground:${DAY_WP}" \
      "com.system76.CosmicBackground.Light:${DAY_WP}" \
      "com.system76.CosmicBackground.Dark:${DARK_WP}"; do
      cfg_id="${mode_pair%%:*}"
      wp_path="${mode_pair#*:}"
      cfg_dir="${base_home}/.config/cosmic/${cfg_id}/v1"
      mkdir -p "${cfg_dir}"
      printf 'true\n' > "${cfg_dir}/same-on-all"
      if [[ ! -f "${cfg_dir}/all" ]] || grep -qE 'poiema-(day|sunset)\.png|system76-cosmic-' "${cfg_dir}/all"; then
        cat > "${cfg_dir}/all" <<EOF
(
    output: "all",
    source: Path("${wp_path}"),
    filter_by_theme: false,
    rotation_frequency: 3600,
    transition_duration: 0,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
EOF
      fi
    done
  done
  chown -R liveuser:liveuser /home/liveuser/.config/cosmic || true
fi

# VM-only diagnostic reporter for CI UEFI QEMU smoke-boot verification of the live ISO.
# Guarded by ConditionVirtualization=vm so it never runs on bare-metal hardware.
cat > /usr/libexec/poiema-live-boot-report <<'EOF'
#!/usr/bin/env bash
set -uo pipefail

OUT="/dev/ttyS0"
if [[ ! -c "${OUT}" ]]; then
  exit 0
fi

log() {
  printf '%s\n' "$*" > "${OUT}" 2>/dev/null || true
}

log "POIEMA_LIVE_SMOKE_START"

LIVE_HOME_OWNER="$(stat -Lc '%U:%G' /home/liveuser 2>/dev/null || echo missing)"
GREETER_OWNER="$(stat -Lc '%U:%G' /var/lib/cosmic-greeter 2>/dev/null || echo missing)"
MNT_REAL_DIR="false"
if [[ ! -L /mnt && -d /mnt ]]; then
  MNT_REAL_DIR="true"
fi
log "POIEMA_CHECK home_liveuser=${LIVE_HOME_OWNER} cosmic_greeter_dir=${GREETER_OWNER} mnt_real_dir=${MNT_REAL_DIR}"

OWNERSHIP_OK="true"
if [[ "${LIVE_HOME_OWNER}" != "liveuser:liveuser" ]]; then
  log "POIEMA_ERR /home/liveuser expected liveuser:liveuser, got ${LIVE_HOME_OWNER}"
  OWNERSHIP_OK="false"
fi
if [[ "${GREETER_OWNER}" != "cosmic-greeter:cosmic-greeter" ]]; then
  log "POIEMA_ERR /var/lib/cosmic-greeter expected cosmic-greeter:cosmic-greeter, got ${GREETER_OWNER}"
  OWNERSHIP_OK="false"
fi
if [[ "${MNT_REAL_DIR}" != "true" ]]; then
  log "POIEMA_ERR /mnt must be a real directory (not a symlink) to avoid Anaconda systemd-tmpfiles exit 73"
  OWNERSHIP_OK="false"
fi

SESSION_OK="false"
for _ in $(seq 1 60); do
  GREETER_ACTIVE="$(systemctl is-active cosmic-greeter.service 2>/dev/null || true)"
  if [[ "${GREETER_ACTIVE}" == "active" ]] \
    && pgrep -u liveuser -x cosmic-comp >/dev/null 2>&1 \
    && (pgrep -u liveuser -x cosmic-panel >/dev/null 2>&1 || pgrep -u liveuser -f poiema-live-welcome >/dev/null 2>&1); then
    sleep 5
    if [[ "$(systemctl is-active cosmic-greeter.service 2>/dev/null || true)" == "active" ]] \
      && pgrep -u liveuser -x cosmic-comp >/dev/null 2>&1; then
      SESSION_OK="true"
      break
    fi
  fi
  sleep 2
done

log "--- liveuser processes ---"
ps -u liveuser -o pid,comm,args --no-headers > "${OUT}" 2>&1 || true

EASY_BAR_OK="false"
if pgrep -u liveuser -f '/usr/bin/poiema-easy-bar' >/dev/null 2>&1; then
  EASY_BAR_OK="true"
fi
log "POIEMA_CHECK easy_bar_running=${EASY_BAR_OK}"

log "--- easy-bar / python / layer-shell journal excerpts ---"
journalctl -b --no-pager | grep -iE 'poiema-easy-bar|Gtk4LayerShell|layer surface|Traceback|TypeError' | tail -n 40 > "${OUT}" 2>&1 || true

if [[ "${OWNERSHIP_OK}" == "true" && "${SESSION_OK}" == "true" && "${EASY_BAR_OK}" == "true" ]]; then
  log "POIEMA_LIVE_SMOKE_PASS cosmic-greeter=active liveuser=cosmic-comp easy-bar=running"
  exit 0
fi

log "POIEMA_LIVE_SMOKE_FAIL ownership=${OWNERSHIP_OK} session=${SESSION_OK} easy_bar=${EASY_BAR_OK}"
log "--- systemctl status cosmic-greeter.service ---"
systemctl status cosmic-greeter.service --no-pager > "${OUT}" 2>&1 || true
log "--- /etc/greetd/cosmic-greeter.toml ---"
cat /etc/greetd/cosmic-greeter.toml > "${OUT}" 2>&1 || true
log "--- loginctl list-sessions ---"
loginctl list-sessions --no-pager > "${OUT}" 2>&1 || true
log "--- processes (greetd/cosmic/liveuser/kmscon) ---"
ps -ef | grep -E 'greetd|cosmic|liveuser|kmscon|poiema' | grep -v grep > "${OUT}" 2>&1 || true
log "--- journalctl (last 120 lines) ---"
journalctl -b --no-pager -n 120 > "${OUT}" 2>&1 || true
log "POIEMA_LIVE_SMOKE_DUMP_END"
exit 1
EOF
chmod 0755 /usr/libexec/poiema-live-boot-report

cat > /etc/systemd/system/poiema-live-boot-report.service <<'EOF'
[Unit]
Description=Project Poiema Live ISO VM Boot Smoke Reporter
ConditionVirtualization=vm
After=graphical.target cosmic-greeter.service
Wants=cosmic-greeter.service

[Service]
Type=oneshot
ExecStart=/usr/libexec/poiema-live-boot-report

[Install]
WantedBy=graphical.target
EOF
systemctl enable poiema-live-boot-report.service

# ---------------------------------------------------------------------------
# 8. Disable background update services that make no sense in a live ISO
# ---------------------------------------------------------------------------
for unit in \
  rpm-ostreed-automatic.timer \
  rpm-ostree-countme.service \
  bootc-fetch-apply-updates.timer \
  poiema-flatpak-update.timer \
  greenboot-healthcheck.service \
  greenboot-set-rollback-trigger.service; do
  if systemctl list-unit-files "${unit}" >/dev/null 2>&1; then
    systemctl disable "${unit}" || true
  fi
done

for gunit in \
  poiema-update-notify.timer \
  poiema-flatpak-update.timer \
  podman-auto-update.timer; do
  if systemctl --global list-unit-files "${gunit}" >/dev/null 2>&1; then
    systemctl --global disable "${gunit}" || true
  fi
done

# Re-assert single kernel invariant before finishing
assert_single_kernel

dnf clean all
