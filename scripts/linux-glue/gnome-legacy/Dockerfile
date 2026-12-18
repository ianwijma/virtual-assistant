# GNOME 42 test desktop (the owner's Pop!_OS 22.04): the legacy extension build runs
# in a real GNOME Shell 42 on X11, under Xvfb. Used by ../gnome-extension-legacy-proof.sh.
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-x11 libglib2.0-bin procps psmisc xvfb xauth \
    gnome-shell gjs mutter gnome-shell-extensions gsettings-desktop-schemas dconf-gsettings-backend \
    libgl1-mesa-dri libegl-mesa0 adwaita-icon-theme fonts-dejavu-core \
    python3 python3-dbus python3-gi gir1.2-glib-2.0 \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
