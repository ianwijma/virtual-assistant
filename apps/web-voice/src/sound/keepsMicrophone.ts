/**
 * Whether the microphone is kept after a call: on an iPhone and an iPad
 * (decision 2686), where iOS asks again each time it is opened. Every browser
 * there is the same, also Chrome and Firefox. An iPad says that it is a
 * Macintosh, and only its touch screen tells them apart. Not tried on a real
 * iPhone or iPad.
 */
export function keepsMicrophone({
  userAgent,
  maxTouchPoints,
}: Pick<Navigator, "userAgent" | "maxTouchPoints">): boolean {
  if (/iPhone|iPad|iPod/.test(userAgent)) return true;
  return userAgent.includes("Macintosh") && maxTouchPoints > 1;
}
