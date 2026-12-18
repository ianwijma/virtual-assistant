# X11 test desktop: Xvfb + openbox, keys injected with xdotool (XTEST).
# Base matches the host (Ubuntu 26.04) so a host-built debug heem-client runs inside.
FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-x11 xvfb openbox xdotool xbindkeys x11-utils procps \
    xdg-desktop-portal xdg-desktop-portal-gtk \
    libwebkit2gtk-4.1-0 libgtk-3-0t64 libayatana-appindicator3-1 librsvg2-2 \
    libasound2t64 ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN useradd -m tester
USER tester
WORKDIR /home/tester
