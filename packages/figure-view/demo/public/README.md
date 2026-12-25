# Demo files

`speech.ogg`: a 6 second mono Ogg Vorbis babble (22.05 kHz, about 9 KB), made
with ffmpeg only (`aevalsrc` harmonics with vibrato, syllable bursts about 3.7
per second, word pauses, band-pass shaping, `libvorbis -q:a 2`). `espeak-ng` was
not installed. It holds no recording and uses no API, so it is free to ship in a
GPLv3 product. It only drives the figure's mouth in the demo.

The figure packages (`*.zip`) are not kept here: `bun run demo:prepare`
copies them from `figures/*/package/`.
