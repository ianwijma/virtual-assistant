# Assets

The project icon: the glass drop, a speech bubble that is also a head,
with two eyes. It is drawn as clear glass with a bright edge and a glow
inside. This is "D2. Glass drop" on
[the second logo board](../docs/design/visual/examples/logo-board-2.html),
and it is decided in [identity](../docs/design/visual/identity.md). Like
the name "Heem", it is a candidate, to be drawn properly once the name is
settled. The icon has no lettering, so it survives a rename.

| File | Use |
|---|---|
| `icon.svg` | The app icon: the mark in white on a tile of the accent. Use it for launchers, the desktop client, the phone app and the browser favicon. |
| `icon-mark.svg` | The mark alone, on a transparent background, for light surfaces such as documents. |
| `icon-symbolic.svg` | The solid small form in one colour, using `currentColor`, for the system tray, GNOME symbolic icons and any size where the glass is faint. |

## Colours

The colours are Tide, the accent a new household starts with (see
[colour](../docs/design/visual/colour.md)).

| Part | Hex | Token |
|---|---|---|
| Tile, top left; the mark's edge | `#0B74B8` | `--accent` (Tide, light) |
| Tile, bottom right; the glow | `#19B8B0` | `--accent-2` (Tide, light) |
| The mark on the tile | `#FFFFFF` | `--on-accent` |
| The eyes on a light surface | `#14161A` | `--text` (light) |

No PNG exports yet. Generate them from `icon.svg` when a client needs them.
