# @heem/ui

The component library, with its Storybook. Every client builds its
screens from these components.

- `src/styles.css` is the one style entry: Tailwind, the generated
  tokens, the Tailwind theme and the bundled fonts.
- `src/motion.ts` gives the timings of the motion tokens to Motion.
- `src/button` holds the first component. The package "S5 Core
  components" builds the 25 core components in `src/core` and moves it
  there.

## Storybook

```sh
bun run --filter @heem/ui storybook        # develop
bun run --filter @heem/ui build-storybook  # build into storybook-static
```

The toolbar switches the scheme, the density and the accent. A
component is checked against its approved page in
`docs/design/visual/components`.

The first story, in light and dark and in both densities:

![The first story](pictures/first-story.png)

The focus ring:

![The focus ring](pictures/first-story-focus.png)
