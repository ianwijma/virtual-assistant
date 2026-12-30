/** Whether this address opens the measurement of the figure, and not the app. */
export const isMeasuringPage = (url: string) =>
  new URL(url).search === "?measure=figure";
