import { HeemIconProvider } from "@heem/assets/icons";
import type { Decorator, Preview } from "@storybook/react-vite";
import { ReducedMotionProvider } from "../src/motion";
import "../src/styles.css";

const accents = [
  "tide",
  "ember",
  "aurora",
  "moss",
  "blossom",
  "cherry",
  "graphite",
];

// The toolbar globals become classes on a wrapper that paints --bg.
// A story with the parameter `ownScheme` sets scheme and density itself,
// so the toolbar's scheme and density are left out for it.
const withHeem: Decorator = (Story, context) => {
  const { scheme, density, accent, motion } = context.globals;
  const own = context.parameters.ownScheme === true;
  const reduced = motion === "reduced";
  const classes = [
    own ? "" : scheme,
    !own && density === "compact" ? "compact" : "",
    `accent-${accent}`,
    reduced ? "reduced-motion" : "",
  ];
  return (
    <div
      className={`${classes.filter(Boolean).join(" ")} min-h-screen bg-bg p-6 text-text`}
    >
      <ReducedMotionProvider reduced={reduced}>
        <HeemIconProvider small>
          <Story />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>
  );
};

const preview: Preview = {
  decorators: [withHeem],
  initialGlobals: {
    scheme: "light",
    density: "roomy",
    accent: "tide",
    motion: "full",
  },
  globalTypes: {
    scheme: {
      description: "Colour scheme",
      toolbar: {
        title: "Scheme",
        icon: "mirror",
        items: ["light", "dark"],
        dynamicTitle: true,
      },
    },
    density: {
      description: "Density",
      toolbar: {
        title: "Density",
        icon: "grid",
        items: ["roomy", "compact"],
        dynamicTitle: true,
      },
    },
    accent: {
      description: "Accent",
      toolbar: {
        title: "Accent",
        icon: "paintbrush",
        items: accents,
        dynamicTitle: true,
      },
    },
    motion: {
      description: "Motion",
      toolbar: {
        title: "Motion",
        icon: "play",
        items: ["full", "reduced"],
        dynamicTitle: true,
      },
    },
  },
  parameters: { layout: "fullscreen" },
};

export default preview;
