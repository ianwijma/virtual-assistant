# KDE Plasma Wayland test desktop: kwin_wayland --virtual + kglobalacceld
# + xdg-desktop-portal-kde. No plasmashell needed for the global shortcut path.
# Base matches the host (Ubuntu 26.04) so a host-built debug heem-client runs inside.

# Stage 1: build the key injector (KWin fake-input protocol client).
FROM ubuntu:26.04 AS injector
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    gcc libc6-dev libwayland-dev libwayland-bin plasma-wayland-protocols
COPY fake-input-key.c /src/fake-input-key.c
RUN cd /src \
    && wayland-scanner client-header /usr/share/plasma-wayland-protocols/fake-input.xml fake-input-client-protocol.h \
    && wayland-scanner private-code /usr/share/plasma-wayland-protocols/fake-input.xml fake-input-protocol.c \
    && gcc -O1 -o /fake-input-key fake-input-key.c fake-input-protocol.c -I. -lwayland-client

# Stage 2: the desktop.
FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus dbus-user-session libglib2.0-bin procps psmisc libcap2-bin \
    kwin-wayland kglobalacceld xdg-desktop-portal xdg-desktop-portal-kde \
    qt6-wayland qt6-qpa-plugins \
    qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
    qml6-module-qtquick-window qml6-module-qtquick-templates qml6-module-qtqml-workerscript \
    qml6-module-org-kde-kirigami qml6-module-org-kde-kquickcontrols \
    qml6-module-org-kde-kcmutils qml6-module-org-kde-kquickcontrolsaddons \
    qml6-module-qt5compat-graphicaleffects \
    libgl1-mesa-dri libegl-mesa0 fonts-dejavu-core \
    python3 python3-gi gir1.2-glib-2.0 \
    libwebkit2gtk-4.1-0 libgtk-3-0t64 libayatana-appindicator3-1 librsvg2-2 \
    libasound2t64 ca-certificates \
    && rm -rf /var/lib/apt/lists/*
# kwin_wayland ships with file capabilities (cap_sys_nice) that an unprivileged
# container cannot grant, so the binary would not even start: drop them.
RUN setcap -r /usr/bin/kwin_wayland
COPY --from=injector /fake-input-key /usr/local/bin/fake-input-key
RUN useradd -m tester
USER tester
WORKDIR /home/tester
