// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { PhoneListeningPage, usePhoneListening } from "./PhoneListeningPage";
import { fakePhoneSettingsApi, phoneListeningValue } from "./phoneSettings";

afterEach(cleanup);

beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

function Page({
  api,
  voiceRecorded,
}: {
  api: ReturnType<typeof fakePhoneSettingsApi>;
  voiceRecorded: boolean;
}) {
  return (
    <ReducedMotionProvider reduced>
      <PhoneListeningPage
        listening={usePhoneListening(api)}
        voiceRecorded={voiceRecorded}
        onRecordVoice={() => {}}
      />
    </ReducedMotionProvider>
  );
}

const isOff = (name: string) =>
  screen.getByLabelText(name).getAttribute("aria-checked") === "false";

test("closed and locked wait for a recorded voice", async () => {
  const api = fakePhoneSettingsApi();
  const choose = vi.spyOn(api, "chooseListening");
  render(<Page api={api} voiceRecorded={false} />);
  await screen.findByLabelText("While the app is open");
  expect(isOff("While the app is open")).toBe(false);
  fireEvent.click(screen.getByLabelText("While the phone is locked"));
  expect(choose).not.toHaveBeenCalled();
  screen.getByText("Record your voice");
});

test("a switch acts at once, and goes back when it was refused", async () => {
  const api = fakePhoneSettingsApi();
  render(<Page api={api} voiceRecorded />);
  fireEvent.click(await screen.findByLabelText("While the phone is locked"));
  expect(isOff("While the phone is locked")).toBe(false);
  expect((await api.listening()).whileLocked).toBe(true);

  vi.spyOn(api, "chooseListening").mockRejectedValue("Not now.");
  fireEvent.click(screen.getByLabelText("While the app is closed"));
  await screen.findByText("Not now.");
  await waitFor(() => expect(isOff("While the app is closed")).toBe(true));
});

test("the row counts the background only with a voice", () => {
  const background = {
    whileAppOpen: false,
    whileAppClosed: true,
    whileLocked: false,
  };
  expect(phoneListeningValue(background, false)).toBe("Off");
  expect(phoneListeningValue(background, true)).toBe("On");
});
