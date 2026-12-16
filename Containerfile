# Allow build scripts to be referenced without being copied into the final image
FROM scratch AS ctx
COPY build_files /
COPY system_files /system_files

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

RUN dnf install -y plymouth-plugin-script && \
    dnf clean all && \
    plymouth-set-default-theme poiema && \
    KERNEL_VERSION=$(rpm -q --qf '%{VERSION}-%{RELEASE}.%{ARCH}\n' kernel-core | head -n 1) && \
    dracut --no-hostonly --kver "$KERNEL_VERSION" --reproducible -v --add ostree -f "/lib/modules/$KERNEL_VERSION/initramfs.img"

# Project Poiema desktop themes, switcher, and default user layout
COPY files/usr/share/poiema/themes /usr/share/poiema/themes
COPY files/usr/bin/poiema-apply-theme /usr/bin/poiema-apply-theme
COPY files/etc/skel/.config/cosmic /etc/skel/.config/cosmic

RUN chmod 0755 /usr/bin/poiema-apply-theme
### LINTING
RUN bootc container lint

# Project Poiema visual desktop layout picker
COPY files/usr/bin/poiema-layout-picker /usr/bin/poiema-layout-picker
COPY files/usr/share/applications/poiema-layout-picker.desktop /usr/share/applications/poiema-layout-picker.desktop

RUN chmod 0755 /usr/bin/poiema-layout-picker && \
    update-desktop-database /usr/share/applications || true

# Install Poiema P symbolic icon and assign it to the COSMIC App Library applet
COPY files/usr/share/icons/hicolor/scalable/apps/*.svg /usr/share/icons/hicolor/scalable/apps/
RUN gtk-update-icon-cache -f -t /usr/share/icons/hicolor && \
    if [ -f /usr/share/applications/com.system76.CosmicAppLibrary.desktop ]; then \
        sed -i 's/^Icon=.*/Icon=poiema-launcher-symbolic/' /usr/share/applications/com.system76.CosmicAppLibrary.desktop; \
    fi

# Project Poiema custom Start Menu with integrated Logout/Power footer
COPY files/usr/bin/poiema-start-menu /usr/bin/poiema-start-menu
COPY files/usr/share/applications/poiema-start-menu.desktop /usr/share/applications/poiema-start-menu.desktop

RUN chmod 0755 /usr/bin/poiema-start-menu && \
    if [ -f /usr/share/applications/com.system76.CosmicAppLibrary.desktop ]; then \
        sed -i 's|^Exec=.*|Exec=/usr/bin/poiema-start-menu|' /usr/share/applications/com.system76.CosmicAppLibrary.desktop; \
    fi && \
    update-desktop-database /usr/share/applications || true
