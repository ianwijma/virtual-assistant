// @vitest-environment jsdom

import { House } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { AppLayout } from "./AppLayout";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

const areas = [{ key: "overview", label: "Overview", icon: House }];

const layout = (extra: {
  sheetOpen?: boolean;
  onSheetOpenChange?: () => void;
}) => (
  <ReducedMotionProvider reduced>
    <AppLayout
      areas={areas}
      barKeys={["overview"]}
      openKey="overview"
      onOpen={() => {}}
      onBarChange={() => {}}
      widthClass="narrow"
      {...extra}
    >
      <p>Page</p>
    </AppLayout>
  </ReducedMotionProvider>
);

test("a controlled sheet follows the prop and only asks to change", () => {
  const onSheetOpenChange = vi.fn();
  const { rerender } = render(layout({ sheetOpen: false, onSheetOpenChange }));
  expect(screen.queryByText("All areas")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /all/i }));
  expect(onSheetOpenChange).toHaveBeenCalledWith(true);
  // The owner has not opened it, so it stays shut.
  expect(screen.queryByText("All areas")).toBeNull();
  rerender(layout({ sheetOpen: true, onSheetOpenChange }));
  expect(screen.getByText("All areas")).toBeTruthy();
});

test("the side bar has the links too, and says why one failed", () => {
  const onPress = vi.fn();
  const onOpen = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <AppLayout
        areas={areas}
        barKeys={["overview"]}
        openKey="overview"
        onOpen={onOpen}
        onBarChange={() => {}}
        widthClass="wide"
        links={[
          {
            key: "admin-panel",
            label: "Admin panel",
            icon: House,
            error: "The admin panel could not be opened.",
            onPress,
          },
        ]}
      >
        <p>Page</p>
      </AppLayout>
    </ReducedMotionProvider>,
  );
  fireEvent.click(screen.getByText("Admin panel"));
  expect(onPress).toHaveBeenCalledOnce();
  expect(onOpen).not.toHaveBeenCalled();
  expect(screen.getByText("The admin panel could not be opened.")).toBeTruthy();
});

test.each(["narrow", "rail", "wide"] as const)(
  "a folded call is muted, ended and unfolded at the %s width",
  (widthClass) => {
    const call = { onUnfold: vi.fn(), onMute: vi.fn(), onEnd: vi.fn() };
    render(
      <ReducedMotionProvider reduced>
        <AppLayout
          areas={areas}
          barKeys={["overview"]}
          openKey="overview"
          onOpen={() => {}}
          onBarChange={() => {}}
          widthClass={widthClass}
          foldedCall={{
            face: null,
            name: "Juno",
            state: "listening",
            ...call,
          }}
        >
          <p>Page</p>
        </AppLayout>
      </ReducedMotionProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Mute" }));
    fireEvent.click(screen.getByRole("button", { name: "End" }));
    expect(call.onUnfold).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole("button", { name: "Juno, unfold the call" }),
    );
    for (const pressed of Object.values(call))
      expect(pressed).toHaveBeenCalledOnce();
  },
);

test("a narrow sheet has no Edit where the four cannot be changed", () => {
  render(
    <ReducedMotionProvider reduced>
      <AppLayout
        areas={areas}
        barKeys={["overview"]}
        openKey="overview"
        onOpen={() => {}}
        onBarChange={() => {}}
        widthClass="narrow"
        pinsChangeable={false}
        startWithSheetOpen
      >
        <p>Page</p>
      </AppLayout>
    </ReducedMotionProvider>,
  );
  expect(screen.getByText("All areas")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
});

test("closing the sheet from outside ends the changing of the bar", () => {
  const withPin = (sheetOpen: boolean) => (
    <ReducedMotionProvider reduced>
      <AppLayout
        areas={areas}
        barKeys={["overview"]}
        openKey="overview"
        onOpen={() => {}}
        onBarChange={() => {}}
        widthClass="narrow"
        sheetOpen={sheetOpen}
        onSheetOpenChange={() => {}}
        pinRequest={{ key: "overview", at: 1 }}
      >
        <p>Page</p>
      </AppLayout>
    </ReducedMotionProvider>
  );
  const { rerender } = render(withPin(true));
  expect(screen.getByRole("button", { name: /^slot 1/i })).toBeTruthy();
  rerender(withPin(false));
  expect(screen.queryByRole("button", { name: /^slot 1/i })).toBeNull();
});
