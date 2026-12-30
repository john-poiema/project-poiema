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

# Brand Anaconda installer icon with Project Poiema icon
if [[ -f /usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg ]]; then
  for target_icon in \
    /usr/share/icons/hicolor/48x48/apps/org.fedoraproject.AnacondaInstaller.svg \
    /usr/share/icons/hicolor/scalable/apps/org.fedoraproject.AnacondaInstaller.svg; do
    mkdir -p "$(dirname "${target_icon}")"
    cp /usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg "${target_icon}"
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
mkdir -p /etc/skel/.config/cosmic/com.system76.CosmicAppList/v1
cat > /etc/skel/.config/cosmic/com.system76.CosmicAppList/v1/favorites <<'EOF'
[
    "poiema-install",
    "poiema-home",
    "com.system76.CosmicFiles",
    "poiema-app-hub",
    "com.system76.CosmicSettings",
    "firefox",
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

# Configure greetd autologin into COSMIC session for liveuser
mkdir -p /etc/greetd
cat > /etc/greetd/config.toml <<'EOF'
[terminal]
vt = 1

[initial_session]
command = "cosmic-session"
user = "liveuser"

[default_session]
command = "cosmic-greeter"
user = "cosmic-greeter"
EOF
systemctl enable cosmic-greeter.service || systemctl enable greetd.service

# ---------------------------------------------------------------------------
# 8. Disable background update services that make no sense in a live ISO
# ---------------------------------------------------------------------------
for unit in \
  rpm-ostreed-automatic.timer \
  rpm-ostree-countme.service \
  bootc-fetch-apply-updates.timer \
  greenboot-healthcheck.service \
  greenboot-set-rollback-trigger.service; do
  if systemctl list-unit-files "${unit}" >/dev/null 2>&1; then
    systemctl disable "${unit}" || true
  fi
done

for gunit in \
  poiema-update-notify.timer \
  podman-auto-update.timer; do
  if systemctl --global list-unit-files "${gunit}" >/dev/null 2>&1; then
    systemctl --global disable "${gunit}" || true
  fi
done

# Re-assert single kernel invariant before finishing
assert_single_kernel

dnf clean all
