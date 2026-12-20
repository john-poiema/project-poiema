#!/usr/bin/env bash
set -euo pipefail

# 1. Update OS Identity (/usr/lib/os-release)
sed -i 's/^NAME=.*/NAME="Project Poiema"/' /usr/lib/os-release
sed -i 's/^PRETTY_NAME=.*/PRETTY_NAME="Project Poiema"/' /usr/lib/os-release
sed -i 's/^ID=.*/ID=poiema/' /usr/lib/os-release
sed -i 's/^ID_LIKE=.*/ID_LIKE="fedora"/' /usr/lib/os-release
sed -i 's|^HOME_URL=.*|HOME_URL="https://github.com/john-poiema/project-poiema-alpha1"|' /usr/lib/os-release
sed -i 's|^SUPPORT_URL=.*|SUPPORT_URL="https://github.com/john-poiema/project-poiema-alpha1/issues"|' /usr/lib/os-release
sed -i 's|^BUG_REPORT_URL=.*|BUG_REPORT_URL="https://github.com/john-poiema/project-poiema-alpha1/issues"|' /usr/lib/os-release
sed -i 's/^DEFAULT_HOSTNAME=.*/DEFAULT_HOSTNAME="poiema"/' /usr/lib/os-release
sed -i 's|^CPE_NAME=.*|CPE_NAME="cpe:/o:projectpoiema:poiema:43"|' /usr/lib/os-release
sed -i 's/^VENDOR_NAME=.*/VENDOR_NAME="Project Poiema"/' /usr/lib/os-release
sed -i 's|^VENDOR_URL=.*|VENDOR_URL="https://github.com/john-poiema/project-poiema-alpha1"|' /usr/lib/os-release
sed -i 's/^LOGO=.*/LOGO=poiema-logo/' /usr/lib/os-release

# 2. Replace System Release Strings
echo "Project Poiema" > /etc/system-release
echo "Project Poiema" > /etc/fedora-release
echo "Project Poiema (\l)" > /etc/issue
echo "Project Poiema" > /etc/issue.net

# 3. Swap System Logos (only runs if your asset paths exist)
if [ -f /usr/share/poiema/assets/logo.png ]; then
    cp /usr/share/poiema/assets/logo.png /usr/share/pixmaps/fedora-logo-icon.png
    cp /usr/share/poiema/assets/logo.png /usr/share/pixmaps/fedora_logo.png
    cp /usr/share/poiema/assets/logo.png /usr/share/pixmaps/system-logo-white.png
fi

if [ -f /usr/share/poiema/assets/poiema-logo.svg ]; then
    mkdir -p /usr/share/icons/hicolor/scalable/apps
    cp /usr/share/poiema/assets/poiema-logo.svg /usr/share/icons/hicolor/scalable/apps/poiema-logo.svg
    gtk-update-icon-cache -f /usr/share/icons/hicolor || true
fi

# 4. Update GRUB distributor name if present
if [ -f /etc/default/grub ]; then
    sed -i 's/^GRUB_DISTRIBUTOR=.*/GRUB_DISTRIBUTOR="Project Poiema"/' /etc/default/grub
fi

echo "Project Poiema rebranding complete."
