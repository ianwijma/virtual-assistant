import { HeemIconProvider } from "@heem/assets/icons";
import type { Decorator, Preview } from "@storybook/react-vite";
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
const withHeem: Decorator = (Story, context) => {
  const { scheme, density, accent } = context.globals;
  const classes = [
    scheme,
    density === "compact" ? "compact" : "",
    `accent-${accent}`,
  ];
  return (
    <div
      className={`${classes.filter(Boolean).join(" ")} min-h-screen bg-bg p-6 text-text`}
    >
      <HeemIconProvider small>
        <Story />
      </HeemIconProvider>
    </div>
  );
};

const preview: Preview = {
  decorators: [withHeem],
  initialGlobals: { scheme: "light", density: "roomy", accent: "tide" },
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
  },
  parameters: { layout: "fullscreen" },
};

export default preview;
