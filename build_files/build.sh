#!/bin/bash
set -ouex pipefail

# Copy Project Poiema system files (sysctl, rpm-ostreed.conf) into image
if [ -d /ctx/system_files ] && [ -n "$(ls -A /ctx/system_files)" ]; then
    cp -a /ctx/system_files/. /
fi

# Ensure zram-generator is installed and clean dnf caches
dnf5 install -y zram-generator
dnf5 clean all

# Apply custom Project Poiema App Store icon to COSMIC Store
if [ -f /usr/share/applications/com.system76.CosmicStore.desktop ]; then
  sed -i 's/^Icon=.*/Icon=poiema-app-store/' /usr/share/applications/com.system76.CosmicStore.desktop
fi

# Refresh desktop icon cache
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor
fi
