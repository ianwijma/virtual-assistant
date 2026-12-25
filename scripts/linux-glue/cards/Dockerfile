# Test desktops for the notification cards: openbox on X11, and on Wayland Sway
# (it has the layer shell) and Weston (it has none, as GNOME).
FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-x11 xvfb openbox xdotool x11-utils procps wmctrl imagemagick sqlite3 xterm \
    weston sway grim libgtk-layer-shell0 python3-gi openssl \
    libwebkit2gtk-4.1-0 libgtk-3-0t64 libayatana-appindicator3-1 librsvg2-2 \
    libasound2t64 libegl1 libgl1 libgles2 ca-certificates fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
