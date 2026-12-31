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

# Remove stock COSMIC wallpapers so the wallpaper picker shows only Project Poiema's curated set
mkdir -p /usr/share/backgrounds/cosmic
rm -rf /usr/share/backgrounds/cosmic/*
if [ -d /usr/share/backgrounds/poiema ]; then
  [ -f /usr/share/backgrounds/poiema/8cec96f2.jpeg ] && ln -sf ../poiema/8cec96f2.jpeg /usr/share/backgrounds/cosmic/01-poiema-lake-day.jpg
  [ -f /usr/share/backgrounds/poiema/9e0da3dc.jpeg ] && ln -sf ../poiema/9e0da3dc.jpeg /usr/share/backgrounds/cosmic/02-poiema-lake-sunset.jpg
  [ -f /usr/share/backgrounds/poiema/poiema-silk-light.jpg ] && ln -sf ../poiema/poiema-silk-light.jpg /usr/share/backgrounds/cosmic/03-poiema-silk-light.jpg
  [ -f /usr/share/backgrounds/poiema/poiema-silk-dark.jpg ] && ln -sf ../poiema/poiema-silk-dark.jpg /usr/share/backgrounds/cosmic/04-poiema-silk-dark.jpg
  [ -f /usr/share/backgrounds/poiema/poiema-dawn-light.jpg ] && ln -sf ../poiema/poiema-dawn-light.jpg /usr/share/backgrounds/cosmic/05-poiema-dawn-light.jpg
  [ -f /usr/share/backgrounds/poiema/poiema-dusk-dark.jpg ] && ln -sf ../poiema/poiema-dusk-dark.jpg /usr/share/backgrounds/cosmic/06-poiema-dusk-dark.jpg
fi

# Replace broken Fedora 45 cosmic-bg system defaults (which reference non-existent
# system76-cosmic-{light,dark}.png and invalid RON `#true`, triggering cosmic-bg#159
# where subsequent wallpaper selection becomes unresponsive).
for mode_pair in \
  "com.system76.CosmicBackground:/usr/share/backgrounds/poiema/8cec96f2.jpeg" \
  "com.system76.CosmicBackground.Light:/usr/share/backgrounds/poiema/8cec96f2.jpeg" \
  "com.system76.CosmicBackground.Dark:/usr/share/backgrounds/poiema/9e0da3dc.jpeg"; do
  cfg_id="${mode_pair%%:*}"
  wp_path="${mode_pair#*:}"
  if [ -f "${wp_path}" ]; then
    mkdir -p "/usr/share/cosmic/${cfg_id}/v1"
    printf 'true\n' > "/usr/share/cosmic/${cfg_id}/v1/same-on-all"
    cat > "/usr/share/cosmic/${cfg_id}/v1/all" <<EOF
(
    output: "all",
    source: Path("${wp_path}"),
    filter_by_theme: false,
    rotation_frequency: 3600,
    transition_duration: 500,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
EOF
  fi
done

# Refresh desktop icon cache
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor
fi
