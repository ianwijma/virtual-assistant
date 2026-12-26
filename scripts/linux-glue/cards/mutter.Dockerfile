# Test desktop for the notification cards: mutter 42, the window manager of
# GNOME 42, on X11. Later releases of mutter have no X11 session.
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-x11 xvfb mutter xdotool x11-utils procps wmctrl imagemagick sqlite3 xterm \
    libgtk-3-0 libayatana-appindicator3-1 librsvg2-2 openssl \
    libasound2 libegl1 libgl1 libgles2 libgl1-mesa-dri ca-certificates fonts-dejavu-core \
    gsettings-desktop-schemas \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
