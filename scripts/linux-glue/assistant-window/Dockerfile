# The test desktops of the cards, with a way to type on Wayland and a sound
# server, without which the app has no voice.
# `run-window-proofs.sh` builds the image it starts from first.
FROM heem-card-desktops
USER root
RUN apt-get update && apt-get install -y --no-install-recommends wtype jq \
    pulseaudio libasound2-plugins \
    && rm -rf /var/lib/apt/lists/*
USER tester
