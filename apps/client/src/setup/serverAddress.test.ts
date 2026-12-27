import { expect, test } from "vitest";
import { readServerAddress } from "./serverAddress";

test.each([
  ["192.168.1.20", "192.168.1.20"],
  ["  Heem.local ", "heem.local"],
  ["192.168.1.20:8443", "192.168.1.20:8443"],
  // Pasted from a browser.
  ["https://192.168.1.20/", "192.168.1.20"],
  ["https://192.168.1.20:8443/settings?a=1#top", "192.168.1.20:8443"],
  ["https://heem.local:443", "heem.local"],
  ["fd00::20", "[fd00::20]"],
  ["[fd00::20]:8443", "[fd00::20]:8443"],
])("%s is the address %s", (typed, address) => {
  expect(readServerAddress(typed)).toBe(address);
});

test.each([
  "",
  "https://",
  "my server",
  "192.168.1",
  "192.168.1.300",
  "heem.local:port",
  "heem.local:99999",
  "alex@example.com",
])("%s is no address", (typed) => {
  expect(readServerAddress(typed)).toBeUndefined();
});
