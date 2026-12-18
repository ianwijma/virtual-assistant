# GNOME Wayland test desktop: gnome-shell --headless (virtual monitor, software GL)
# + xdg-desktop-portal-gnome. Keys are injected inside gnome-shell (unsafe mode).
FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-user-session libglib2.0-bin procps psmisc \
    gnome-shell mutter gnome-session-bin gsettings-desktop-schemas dconf-gsettings-backend \
    xdg-desktop-portal xdg-desktop-portal-gnome xdg-desktop-portal-gtk \
    libgl1-mesa-dri libegl-mesa0 mesa-vulkan-drivers adwaita-icon-theme fonts-dejavu-core \
    python3 python3-gi gir1.2-glib-2.0 \
    libwebkit2gtk-4.1-0 libgtk-3-0t64 libayatana-appindicator3-1 librsvg2-2 \
    libasound2t64 ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
