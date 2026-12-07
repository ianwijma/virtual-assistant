/** The two colours of an accent of one's own, or of a ready pair, as CSS colours. */
export type AccentColours = [string, string];

/** The seven built-in accents, in the order of the picker. */
export const builtInAccents = [
  "tide",
  "ember",
  "aurora",
  "moss",
  "blossom",
  "cherry",
  "graphite",
] as const;

/** The name of an accent as the picker shows it: "ember" is "Ember". */
export function accentName(accent: string) {
  return accent.charAt(0).toUpperCase() + accent.slice(1);
}

/** The pairs of colours that go together, as the page draws them. */
export const readyPairs: AccentColours[] = [
  ["#0F7B8A", "#F2C14E"],
  ["#3B4CCA", "#F28BB3"],
  ["#2E7D5B", "#E9D8A6"],
  ["#8E3B9E", "#FF9E7A"],
  ["#E0457B", "#F2A93B"],
  ["#1D6FB8", "#6FD3C0"],
  ["#B5472E", "#F0C987"],
  ["#4C5BD4", "#7FE0D0"],
  ["#D1495B", "#EDAE49"],
  ["#2A9D8F", "#E9C46A"],
  ["#5E4AE3", "#F08A5D"],
  ["#3A7D44", "#F4D35E"],
];

/** Whether two pairs are the same two colours, in the same order. */
export function isSamePair(
  first: AccentColours | undefined,
  second: AccentColours | undefined,
) {
  return (
    first !== undefined &&
    second !== undefined &&
    first[0].toLowerCase() === second[0].toLowerCase() &&
    first[1].toLowerCase() === second[1].toLowerCase()
  );
}
