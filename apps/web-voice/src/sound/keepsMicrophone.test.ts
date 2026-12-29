import { expect, test } from "vitest";
import { keepsMicrophone } from "./keepsMicrophone";

const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15";

test("the microphone is kept on an iPhone and an iPad alone", () => {
  const keeps = (userAgent: string, maxTouchPoints = 5) =>
    keepsMicrophone({ userAgent, maxTouchPoints });
  expect(keeps("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) CriOS/130")).toBe(
    true,
  );
  expect(keeps("Mozilla/5.0 (iPad; CPU OS 18_0) FxiOS/130")).toBe(true);
  // An iPad that asks for the page of a computer.
  expect(keeps(mac)).toBe(true);
  expect(keeps(mac, 0)).toBe(false);
  expect(keeps("Mozilla/5.0 (Linux; Android 15) Chrome/130")).toBe(false);
});
