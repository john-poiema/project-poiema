# Allow build scripts to be referenced without being copied into the final image
FROM scratch AS ctx
COPY build_files /
COPY system_files /system_files

# Build Poiema App Hub (native Rust + GTK4 binary, compiled cleanly in its own stage)
FROM quay.io/fedora-ostree-desktops/cosmic-atomic:45 AS app-hub-builder
RUN dnf install -y rust cargo gtk4-devel gcc pkgconf-pkg-config && dnf clean all
ENV CARGO_HOME=/tmp/cargo HOME=/tmp
WORKDIR /src/poiema-app-hub
COPY src/poiema-app-hub/Cargo.toml src/poiema-app-hub/Cargo.lock ./
COPY src/poiema-app-hub/src ./src
RUN cargo build --release --locked

# Base Image
FROM quay.io/fedora-ostree-desktops/cosmic-atomic:45

### MODIFICATIONS
RUN --mount=type=bind,from=ctx,source=/,target=/ctx \
    --mount=type=cache,dst=/var/cache \
    --mount=type=cache,dst=/var/log \
    --mount=type=tmpfs,dst=/tmp \
    /ctx/build.sh

# Install Project Poiema Plymouth boot splash and default kargs
COPY files/usr/share/plymouth/themes/poiema /usr/share/plymouth/themes/poiema
COPY files/usr/lib/bootc/kargs.d/10-poiema-plymouth.toml /usr/lib/bootc/kargs.d/10-poiema-plymouth.toml

RUN dnf install -y plymouth-plugin-script dracut-live && \
    dnf clean all && \
    plymouth-set-default-theme poiema && \
    KERNEL_VERSION=$(rpm -q --qf '%{VERSION}-%{RELEASE}.%{ARCH}\n' kernel-core | head -n 1) && \
    dracut --no-hostonly --kver "$KERNEL_VERSION" --reproducible -v --add "ostree dmsquash-live dmsquash-live-autooverlay pollcdrom" -f "/lib/modules/$KERNEL_VERSION/initramfs.img"

# Project Poiema desktop themes, switcher, and default user layout
COPY files/usr/share/poiema/themes /usr/share/poiema/themes
COPY files/usr/bin/poiema-apply-theme /usr/bin/poiema-apply-theme
COPY files/etc/skel/.config/cosmic /etc/skel/.config/cosmic

RUN chmod 0755 /usr/bin/poiema-apply-theme
### LINTING
# Project Poiema visual desktop layout picker
COPY files/usr/bin/poiema-layout-picker /usr/bin/poiema-layout-picker
COPY files/usr/share/poiema/layout-previews /usr/share/poiema/layout-previews
COPY files/usr/share/applications/poiema-layout-picker.desktop /usr/share/applications/poiema-layout-picker.desktop

RUN chmod 0755 /usr/bin/poiema-layout-picker && \
    update-desktop-database /usr/share/applications || true

# Assign full-color Poiema P icon to COSMIC's native App Library applet
COPY files/usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg /usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg
COPY files/usr/share/icons/hicolor/scalable/apps/poiema-launcher.svg /usr/share/icons/hicolor/scalable/apps/distributor-logo.svg
COPY files/usr/share/icons/hicolor/512x512/apps/poiema-layout-picker.png /usr/share/icons/hicolor/512x512/apps/poiema-layout-picker.png
COPY files/usr/share/icons/hicolor/symbolic/status/poiema-update-symbolic.svg /usr/share/icons/hicolor/symbolic/status/poiema-update-symbolic.svg
COPY files/usr/share/icons/hicolor/128x128/status/poiema-update.png /usr/share/icons/hicolor/128x128/status/poiema-update.png
RUN FEDORA_VER="$(rpm -E %fedora)" && rpm --import "https://repos.fyralabs.com/terra${FEDORA_VER}/key.asc" && dnf install -y --repofrompath="terra,https://repos.fyralabs.com/terra${FEDORA_VER}" --setopt="terra.gpgkey=https://repos.fyralabs.com/terra${FEDORA_VER}/key.asc" --setopt="terra.gpgcheck=1" cosmic-ext-applet-weather && dnf clean all

# Online Accounts GUI
RUN dnf install -y \
    gnome-online-accounts gnome-control-center \
    gnome-online-accounts-gtk gnome-keyring gnome-keyring-pam \
    gvfs-goa \
    evolution-data-server \
    gnome-calendar && \
    dnf clean all

# COSMIC panel calendar & agenda applet (syncs via Evolution Data Server)
RUN FEDORA_VER="$(rpm -E %fedora)" && rpm --import "https://repos.fyralabs.com/terra${FEDORA_VER}/key.asc" && dnf install -y --repofrompath="terra,https://repos.fyralabs.com/terra${FEDORA_VER}" --setopt="terra.gpgkey=https://repos.fyralabs.com/terra${FEDORA_VER}/key.asc" --setopt="terra.gpgcheck=1" \
    cosmic-ext-applet-calendar && \
    dnf clean all
RUN dnf install -y gtk4-layer-shell && dnf clean all
COPY files/usr/bin/poiema-easy-bar /usr/bin/poiema-easy-bar
COPY files/usr/share/icons/ /usr/share/icons/
RUN if [ -f /usr/share/applications/org.gnome.Settings.desktop ]; then sed -i "s/^NoDisplay=.*/NoDisplay=true/" /usr/share/applications/org.gnome.Settings.desktop; grep -q "^NoDisplay=" /usr/share/applications/org.gnome.Settings.desktop || echo "NoDisplay=true" >> /usr/share/applications/org.gnome.Settings.desktop; fi
COPY files/etc/xdg/autostart/ /etc/xdg/autostart/
RUN systemctl --global enable gnome-keyring-daemon.socket && \
    if [ -f /etc/pam.d/cosmic-greeter ] && ! grep -q "pam_gnome_keyring.so" /etc/pam.d/cosmic-greeter; then \
      echo "auth       optional     pam_gnome_keyring.so" >> /etc/pam.d/cosmic-greeter && \
      echo "session    optional     pam_gnome_keyring.so auto_start" >> /etc/pam.d/cosmic-greeter; \
    fi
COPY files/usr/bin/poiema-home /usr/bin/poiema-home
COPY files/usr/share/applications/poiema-home.desktop /usr/share/applications/poiema-home.desktop
RUN chmod +x /usr/bin/poiema-home

# Project Poiema App Hub (native Rust + GTK4 binary)
COPY --from=app-hub-builder /src/poiema-app-hub/target/release/poiema-app-hub /usr/bin/poiema-app-hub
COPY files/usr/share/applications/poiema-app-hub.desktop /usr/share/applications/poiema-app-hub.desktop
RUN chmod 0755 /usr/bin/poiema-app-hub && \
    update-desktop-database /usr/share/applications || true
COPY files/usr/lib/bootc-image-builder/iso.yaml /usr/lib/bootc-image-builder/iso.yaml
RUN dnf install -y shim-x64 grub2-efi-x64 grub2-efi-x64-cdboot dracut-live && \
    mkdir -p /boot/efi/EFI/fedora /boot/efi/EFI/BOOT && \
    cp -av /usr/lib/efi/shim/*/EFI/fedora/. /boot/efi/EFI/fedora/ || true && \
    cp -av /usr/lib/efi/shim/*/EFI/BOOT/. /boot/efi/EFI/BOOT/ || true && \
    cp -av /usr/lib/efi/grub2/*/EFI/fedora/. /boot/efi/EFI/fedora/ || true && \
    ls -laR /boot/efi/EFI && \
    dnf clean all
RUN gtk-update-icon-cache -f -t /usr/share/icons/hicolor && \
    for f in /usr/share/applications/com.system76.CosmicAppLibrary.desktop /usr/share/applications/com.system76.CosmicAppletAppLibrary.desktop; do \
        if [ -f "$f" ]; then \
            sed -i 's|^Icon=.*|Icon=poiema-launcher|' "$f"; \
        fi; \
    done

# Project Poiema post-login splash screen
COPY files/usr/share/poiema/splash /usr/share/poiema/splash

# Brand COSMIC Greeter login screen background
COPY files/var/lib/cosmic-greeter/.config/cosmic/com.system76.CosmicBackground/v1/all /var/lib/cosmic-greeter/.config/cosmic/com.system76.CosmicBackground/v1/all
RUN chown -R cosmic-greeter:cosmic-greeter /var/lib/cosmic-greeter/.config

# Retain Plymouth splash until greetd/cosmic-greeter takes over
COPY files/etc/systemd/system/plymouth-quit.service.d /etc/systemd/system/plymouth-quit.service.d

# Project Poiema gentle-restart update notifier
COPY files/usr/bin/poiema-update-notify /usr/bin/poiema-update-notify
COPY files/usr/lib/systemd/user/poiema-update-notify.service /usr/lib/systemd/user/poiema-update-notify.service
COPY files/usr/lib/systemd/user/poiema-update-notify.timer /usr/lib/systemd/user/poiema-update-notify.timer
RUN chmod 0755 /usr/bin/poiema-update-notify && \
    systemctl --global enable poiema-update-notify.timer

# Project Poiema contrast-aware theme engine (poiema-contrast)
RUN dnf install -y python3-pillow && dnf clean all
COPY files/usr/bin/poiema-contrast /usr/bin/poiema-contrast
COPY files/usr/share/poiema/contrast /usr/share/poiema/contrast
COPY files/usr/lib/systemd/user/poiema-contrast.service /usr/lib/systemd/user/poiema-contrast.service
COPY files/usr/lib/systemd/user/poiema-contrast-wallpaper.path /usr/lib/systemd/user/poiema-contrast-wallpaper.path
RUN chmod 0755 /usr/bin/poiema-contrast && \
    systemctl --global enable poiema-contrast.service poiema-contrast-wallpaper.path

# Project Poiema Welcome App
COPY files/usr/bin/poiema-welcome /usr/bin/poiema-welcome
COPY files/usr/share/applications/poiema-welcome.desktop /usr/share/applications/poiema-welcome.desktop
COPY files/etc/skel/.config/autostart/poiema-welcome.desktop /etc/skel/.config/autostart/poiema-welcome.desktop
RUN chmod 0755 /usr/bin/poiema-welcome && \
    update-desktop-database /usr/share/applications || true

RUN bootc container lint

# Rebrand visible OS references to Project Poiema
COPY build_files/rebrand.sh /tmp/rebrand.sh
RUN /tmp/rebrand.sh && rm -f /tmp/rebrand.sh


# Install Deja Dup for the Welcome app's "Protect your files" step
RUN dnf install -y deja-dup && dnf clean all

# --- Live ISO User & Autologin Setup ---
RUN useradd -m -G wheel -s /bin/bash liveuser && \
    passwd -d liveuser && \
    echo "liveuser ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/liveuser && \
    chmod 440 /etc/sudoers.d/liveuser && \
    mkdir -p /etc/greetd && \
    cat <<'GREETD_EOF' > /etc/greetd/config.toml
[terminal]
vt = 1

[initial_session]
command = "cosmic-session"
user = "liveuser"

[default_session]
command = "cosmic-greeter"
user = "cosmic-greeter"
GREETD_EOF
RUN systemctl enable cosmic-greeter.service || systemctl enable greetd.service
