# Logo

The project icon: the butterfly, the household's default assistant, from
the front and with two eyes. It is the drawing of the tray icon. The app
icon is the butterfly in white on a tile of the accent. It is decided in
[identity](../../../docs/design/visual/identity.md). It has no lettering.

| File | Use |
|---|---|
| `icon.svg` | The app icon, for 48 pixels and more. |
| `icon-small.svg` | The app icon for 32 pixels and less: the butterfly is larger in its tile, its eyes are further apart and it has no feelers. The favicon is this one. |
| `icon-mark.svg` | The butterfly alone in the accent, on a transparent background, for light surfaces such as documents. |
| `icon-symbolic.svg` | The butterfly in one colour, using `currentColor`, for GNOME symbolic icons and the like. |

## Changing it

No icon is drawn by hand. The drawing is in
[make-icons.ts](../scripts/make-icons.ts), and `just icons` makes every
file from it. They are kept in git:

| Where | What |
|---|---|
| This folder | The four files above |
| `apps/client/src-tauri/icons` | The desktop's icon, drawn once for each size from 16 to 512 |
| `apps/client/src-tauri/gen/android/app/src/main/res` | Android's adaptive icon, with its one-colour form, as vectors |
| `apps/web-admin/public` | The favicon, and the icon for an iPhone's home screen |
| `apps/web-voice/public` | The same, and the two icons that the web app's manifest names |
| `apps/server/src/bootstrap/pages/install-page.html` | The favicon of the server's certificate page, in the one line of its icon |

The tray icon (`apps/client/src-tauri/icons/tray.svg`) is a copy apart from it.

## Colours

The colours are Tide, the accent a new household starts with (see
[colour](../../../docs/design/visual/colour.md)).

| Part | Hex | Token |
|---|---|---|
| Tile, top left | `#0B74B8` | `--accent` (Tide, light) |
| Tile, bottom right | `#19B8B0` | `--accent-2` (Tide, light) |
| The butterfly on the tile | `#FFFFFF` | `--on-accent` |
