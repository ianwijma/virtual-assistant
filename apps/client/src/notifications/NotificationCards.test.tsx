// @vitest-environment jsdom

import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { type CardEntry, NotificationCards } from "./NotificationCards";

afterEach(cleanup);

const ringing: CardEntry = {
  id: "pasta",
  icon: null,
  title: "Timer",
  text: "Pasta",
  time: "now",
};

/** The places in the layer that take a click themselves. */
const taking = () =>
  document.querySelectorAll("[data-notification-cards] > .pointer-events-auto")
    .length;

test("the layer takes clicks only while it has a card", () => {
  const { rerender } = render(<NotificationCards cards={[]} />);
  expect(taking()).toBe(0);
  rerender(<NotificationCards cards={[]} ringing={[ringing]} />);
  expect(taking()).toBe(1);
  rerender(<NotificationCards cards={[]} ringing={[ringing]} held />);
  expect(taking()).toBe(0);
});
