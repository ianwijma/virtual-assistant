/** The value of the Figure select for an assistant without a figure. */
export const NO_FIGURE = "";

/**
 * The figures an assistant can have: the ones shipped in the server program
 * (`FigureCatalog::shipped` in `apps/server/src/figures`). No message lists
 * them, so keep the two in step.
 */
const SHIPPED_FIGURES = [
  { value: "butterfly", label: "Butterfly" },
  { value: "axolotl", label: "Axolotl" },
  { value: "bee", label: "Bee" },
];

/** The options of the Figure select. A stored figure that is not listed stays visible, as it is. */
export function figureOptions(chosen: string) {
  const options = [
    ...SHIPPED_FIGURES,
    { value: NO_FIGURE, label: "No figure" },
  ];
  return options.some((one) => one.value === chosen)
    ? options
    : [...options, { value: chosen, label: chosen }];
}
