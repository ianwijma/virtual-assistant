# @heem/tokens

The design tokens of Heem: colours, type, space, shape, density, motion.

- `src/` holds the source (`heem.resolver.json` and the token files).
- `generated/` holds what comes from it: `tokens.css`, `tailwind.css` and
  `motion.ts`. Do not edit these by hand.

## Regenerate and check

    bun run --filter @heem/tokens generate
    bun run --filter @heem/tokens typecheck

## Switch a page

Put a class on any element; everything inside follows it.

| What | Classes |
|---|---|
| Scheme | `light`, `dark` (none: follows the system) |
| Density | `compact` (none: roomy) |
| Accent | `accent-tide`, `-ember`, `-aurora`, `-moss`, `-blossom`, `-cherry`, `-graphite` |
| Motion | `reduced-motion` |

## Every Vite app must

Keep `light-dark()` as it is: set `build.cssTarget: "esnext"`, as in
`packages/ui/.storybook/main.ts`. Otherwise the minifier rewrites it into a
form that is worked out once at `:root`, and a `.dark` part inside a light
page stays light.
