# GNOME on Wayland, without a screen, for the window of the notification cards and
# for what a shared screen looks like in PipeWire. BASE picks the version of GNOME:
# ubuntu:22.04 has 42 (the legacy extension), 26.04 has 50 and 26.10 has 51.
ARG BASE=ubuntu:26.04
FROM ${BASE}
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-user-session libglib2.0-bin procps \
    gnome-shell mutter gjs gsettings-desktop-schemas dconf-gsettings-backend \
    pipewire pipewire-bin wireplumber \
    libgl1-mesa-dri libegl-mesa0 adwaita-icon-theme fonts-dejavu-core \
    python3 python3-gi gir1.2-gtk-3.0 python3-dbus \
    && rm -rf /var/lib/apt/lists/*
# What the app needs of the system, and what its proof uses.
RUN apt-get update && apt-get install -y --no-install-recommends \
    libayatana-appindicator3-1 librsvg2-2 libegl1 libgl1 libgles2 ca-certificates \
    "$(apt-cache show libasound2t64 >/dev/null 2>&1 && echo libasound2t64 || echo libasound2)" \
    sqlite3 imagemagick \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
