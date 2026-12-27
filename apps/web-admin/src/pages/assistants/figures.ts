/** The value of the Figure select for an assistant without a figure. */
export const NO_FIGURE = "";

/** What a person can choose on a figure: its colour, its kind or its pattern. */
interface FigureLook {
  /** The option's name in `figures/<figure>/figure.toml`. */
  option: string;
  label: string;
  /** The choices by the names in `figure.toml`. The first is the figure's own look. */
  choices: { value: string; label: string }[];
}

/**
 * The figures an assistant can have: the ones shipped in the server program
 * (`FigureCatalog::shipped` in `apps/server/src/figures`). No message lists
 * them, so keep the two in step. A test compares the looks with the manifests.
 */
const SHIPPED_FIGURES: { value: string; label: string; look: FigureLook }[] = [
  {
    value: "butterfly",
    label: "Butterfly",
    look: {
      option: "pattern",
      label: "Wing pattern",
      choices: [
        { value: "own", label: "Own colours" },
        { value: "monarch", label: "Monarch" },
        { value: "morpho", label: "Blue Morpho" },
        { value: "swallowtail", label: "Swallowtail" },
        { value: "peacock", label: "Peacock" },
        { value: "glasswing", label: "Glasswing" },
        { value: "emerald", label: "Emerald swallowtail" },
        { value: "emperor", label: "Purple Emperor" },
        { value: "sunset", label: "Sunset" },
        { value: "orangetip", label: "Orange-tip" },
      ],
    },
  },
  {
    value: "axolotl",
    label: "Axolotl",
    look: {
      option: "colour",
      label: "Colour",
      choices: [
        { value: "pink", label: "Pink" },
        { value: "wild", label: "Wild" },
        { value: "gold", label: "Gold" },
        { value: "cyan", label: "Cyan" },
        { value: "blue", label: "Blue" },
        { value: "lavender", label: "Lavender" },
        { value: "mint", label: "Mint" },
        { value: "albino", label: "Albino" },
        { value: "melanoid", label: "Melanoid" },
      ],
    },
  },
  {
    value: "bee",
    label: "Bee",
    look: {
      option: "kind",
      label: "Kind of bee",
      choices: [
        { value: "own", label: "Own colours" },
        { value: "honey", label: "Honey bee" },
        { value: "bumble", label: "Bumblebee" },
        { value: "redtail", label: "Red-tailed bumblebee" },
        { value: "carpenter", label: "Carpenter bee" },
        { value: "orchid", label: "Orchid bee" },
        { value: "blueband", label: "Blue-banded bee" },
      ],
    },
  },
];

/** The options of the Figure select. A stored figure that is not listed stays visible, as it is. */
export function figureOptions(chosen: string) {
  const options = [
    ...SHIPPED_FIGURES.map(({ value, label }) => ({ value, label })),
    { value: NO_FIGURE, label: "No figure" },
  ];
  return options.some((one) => one.value === chosen)
    ? options
    : [...options, { value: chosen, label: chosen }];
}

/** What can be chosen on this figure, if anything. */
export function figureLook(figure: string): FigureLook | undefined {
  return SHIPPED_FIGURES.find((one) => one.value === figure)?.look;
}

/**
 * The choice that shows. A choice that no longer exists shows the figure's own
 * look, as the figure itself does.
 */
export function chosenLook(
  look: FigureLook,
  choices: Record<string, string>,
): string {
  const chosen = choices[look.option];
  const known = look.choices.some((one) => one.value === chosen);
  return known && chosen ? chosen : (look.choices[0]?.value ?? "");
}
