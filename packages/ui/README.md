# @heem/ui

The component library, with its Storybook. Every client builds its
screens from these components.

- `src/styles.css` is the one style entry: Tailwind, the generated
  tokens, the Tailwind theme and the bundled fonts.
- `src/motion.ts` gives the timings of the motion tokens to Motion.
- `src/core` holds the 26 core components, one folder each.
- `src/composed/conversation` holds the 10 composed components for
  notifications and the conversation, one folder each.

## The core components

All are exported from `src/core/index.ts`. The folder name is the page's
name in `docs/design/visual/components/core`.

| Component | Folder | Main exports |
|---|---|---|
| Avatar | `avatar` | `Avatar`, `AvatarStack`, `AvatarLine`, `AccountChoice`, `Character` |
| Badge | `badge` | `Dot`, `Count`, `Badged` |
| Banner | `banner` | `Banner`, `BannerSlot` |
| Bubble | `bubble` | `Chat`, `Bubble`, `BubbleTime`, `LiveLine` |
| Button | `button` | `Button` |
| Checkbox | `checkbox` | `Checkbox` |
| Chip | `chip` | `Chip`, `ChoiceChip`, `PersonChip`, `ChipRow` |
| Code | `code` | `Code` |
| Field | `field` | `Field`, `MessageField`, `FieldMessage` |
| Icon | `icon` | `Icon`, `IconBox`, `IconSymbol` |
| Key | `key` | `Key`, `Keys`, `Hint`, `Hints` |
| Label | `label` | `Label`, `Path`, `Divider`, `EmptyLine`, `NoteOk`, `NoteError` |
| Link | `link` | `Link`, `BackLink` |
| Menu | `menu` | `Menu`, `MenuItem`, `MenuHeading`, `MenuSeparator`, `MenuButton` |
| Progress | `progress` | `WaitLine`, `Loader`, `Steps`, `Bar`, `LevelBars`, `TimingStrip` |
| Radio | `radio` | `Radio`, `RadioGroup`, `Choice`, `ChoiceCard` |
| Round button | `round-button` | `RoundButton`, `RoundButtonRow` |
| Row | `row` | `List`, `Row`, `RowValue`, `RowTime`, `RowNumber`, `RowChevron` |
| Search | `search` | `Search`, `Highlight`, `SearchResults` |
| Segmented | `segmented` | `Segmented` |
| Select | `select` | `Select` |
| Selector | `selector` | `Selector`, its types `SelectorProvider`, `SelectorEntry`, `SelectorEntryKey`, and `sameEntry` |
| Slider | `slider` | `Slider` |
| Surface | `surface` | `Backdrop`, `Glass`, `Surface`, `Scrim` |
| Swatch | `swatch` | `Swatch`, `SwatchRow`, `SwatchPairs`, `ColourWell` |
| Toggle | `toggle` | `Toggle`, `Setting` |

Each folder also holds the stories (`<Name>.stories.tsx`). Story-only
helpers (`Cell`, `Cells`, `OnGlass`, `StoryGrid`...) are in `src/core/story`.
`src/core/shared/hooks.ts` holds the hooks the components share.

### Using them

- `Glass` and `Surface` set `data-glass` / `data-surface` on their root.
  Controls inside follow it and take their ground for glass or for a
  plain surface. Put a control inside one of them, not on the bare page.
- Only the token spacing steps exist (1, 2, 3, 4, 5, 6, 8, 10, 12, 16).
  `p-0`, `gap-1.5` or `w-24` make nothing: use an arbitrary value such as
  `p-[0px]`. The same goes for raw colours and `font-semibold`; use the
  tokens or `[font-weight:600]`.
- Write every class name out in full. A name built with a template
  string is never seen by Tailwind.
- Reduced motion follows the app's `reduced-motion` setting and the
  system's. Use `useIsReducedMotion` from `src/core/shared/hooks.ts`.

## Storybook

```sh
bun run --filter @heem/ui storybook        # develop
bun run --filter @heem/ui build-storybook  # build into storybook-static
```

The toolbar switches the scheme, the density and the accent. A
component is checked against its approved page in
`docs/design/visual/components`.

### Pointer states as stills

A story cannot hold the pointer, so it uses `storybook-addon-pseudo-states`:

1. Give the element a marker, such as `data-state="hover"`.
2. Set the story parameter `pseudo: { hover: ['[data-state="hover"]'] }`.
   The keys are `hover`, `active`, `focusVisible` and `focusWithin`.
3. The addon copies the `:hover` rules onto the marked element.
4. It does this when the story is rendered. A story with endless Motion
   animations is marked rendered only after about 5 seconds, so wait for
   that before taking a picture.

The first story, in light and dark and in both densities:

![The first story](pictures/first-story.png)

The focus ring:

![The focus ring](pictures/first-story-focus.png)
