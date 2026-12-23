// @vitest-environment jsdom

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { ReducedMotionProvider } from "../../motion";
import type { A2uiMessage } from "../A2uiScreen";
import { CardHost } from "./CardHost";
import { ComposedCard, type ComposedCardProps } from "./ComposedCard";
import { composedCatalogs } from "./composedCatalogs";
import { cardsCatalogId, catalogueFiles, fileText } from "./schemas";

const basicId =
  "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

beforeAll(() => {
  // jsdom has neither; the core components ask for them.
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

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  pressed(undefined);
});

/** Whether the browser says a person has just pressed something. */
function pressed(isActive: boolean | undefined) {
  Object.defineProperty(navigator, "userActivation", {
    configurable: true,
    value: isActive === undefined ? undefined : { isActive },
  });
}

const ours = new Set([
  "Label",
  "Select",
  "Toggle",
  "Segmented",
  "RadioChoices",
]);

/** A card as the server sends it: one message, each component with its catalogue. */
function card(
  components: Record<string, Record<string, unknown>>,
  dataModel: Record<string, unknown> = {},
): A2uiMessage[] {
  return [
    {
      version: "1.0",
      createSurface: {
        surfaceId: "card-1",
        components: Object.entries(components).map(([id, component]) => ({
          id,
          "@catalogId": ours.has(String(component.component))
            ? cardsCatalogId
            : basicId,
          ...component,
        })),
        dataModel,
      },
    },
  ];
}

function show(
  messages: A2uiMessage[],
  props: Partial<ComposedCardProps> = {},
  openUrl = vi.fn(),
) {
  const draw = (changed: Partial<ComposedCardProps>) => (
    <ReducedMotionProvider reduced>
      <CardHost parts={{ openUrl }}>
        <ComposedCard messages={messages} {...props} {...changed} />
      </CardHost>
    </ReducedMotionProvider>
  );
  const view = render(draw({}));
  return {
    openUrl,
    view,
    change: (changed: Partial<ComposedCardProps>) =>
      view.rerender(draw(changed)),
  };
}

const form = card(
  {
    root: { component: "Column", children: ["name", "quiet", "send"] },
    name: {
      component: "TextField",
      label: "Name",
      value: { "@path": "/form/name" },
    },
    quiet: {
      component: "Toggle",
      label: "Quiet",
      value: { "@path": "/form/quiet" },
    },
    send: {
      component: "Button",
      child: "sendText",
      action: { event: { name: "save", context: { place: "Hall" } } },
    },
    sendText: { component: "Text", text: "Save" },
  },
  { form: { name: "Alex", quiet: false } },
);

test("the drawn components have exactly the schemas the server checks with", () => {
  const [basic, cards] = composedCatalogs(() => {});
  const files = catalogueFiles();
  expect(basic && fileText(basic)).toBe(files["basic.json"]);
  // The device draws more than the model is offered: what the server alone
  // sends, and what it adds to a picker.
  const components = (text: string) => JSON.parse(text).components;
  const drawnCards = components(cards ? fileText(cards) : "{}");
  for (const [name, schema] of Object.entries<{ properties: object }>(
    components(files["cards.json"]),
  )) {
    expect(drawnCards[name]?.properties).toMatchObject(schema.properties);
  }
});

test("a card keeps its first data, and an answer brings what was entered as typed", async () => {
  const onAnswer = vi.fn();
  show(form, { onAnswer });
  const name = await screen.findByLabelText<HTMLInputElement>("Name");
  expect(name.value).toBe("Alex");

  fireEvent.change(name, { target: { value: ' Ada "A" <b> ' } });
  fireEvent.click(screen.getByRole("switch", { name: "Quiet" }));
  expect(name.value).toBe(' Ada "A" <b> ');
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(() =>
    expect(onAnswer.mock.calls).toEqual([
      [
        "save",
        { place: "Hall" },
        { form: { name: ' Ada "A" <b> ', quiet: true } },
      ],
    ]),
  );
});

test("what the inputs show is what is sent, also when nobody touched them", async () => {
  const onAnswer = vi.fn();
  const input = (component: string, path: string, more = {}) => ({
    component,
    label: path,
    value: { "@path": `/${path}` },
    ...more,
  });
  const options = [{ label: "Hall", value: "hall" }];
  show(
    card(
      {
        root: {
          component: "Column",
          children: ["a", "b", "c", "d", "e", "f", "send"],
        },
        a: input("Slider", "offStep", { max: 100, steps: 10 }),
        b: input("Slider", "missing", { min: 5, max: 20 }),
        c: input("Toggle", "off"),
        d: input("Select", "gone", { options }),
        e: input("Segmented", "empty", { options }),
        f: input("DateTimeInput", "day", { enableDate: true }),
        send: {
          component: "Button",
          child: "words",
          action: { event: { name: "save" } },
        },
        words: { component: "Text", text: "Save" },
      },
      { offStep: 25, gone: "attic", empty: "", day: "next Friday" },
    ),
    { onAnswer },
  );
  const slider = await screen.findByLabelText<HTMLInputElement>("offStep");
  expect(slider.value).toBe("30");
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(onAnswer.mock.calls[0]?.[2]).toEqual({
      offStep: 30,
      missing: 5,
      off: false,
      gone: "",
      empty: "",
      day: "",
    }),
  );
});

test("a select on the same place does not erase what is typed", async () => {
  const at = { "@path": "/room" };
  show(
    card({
      root: { component: "Column", children: ["pick", "type"] },
      pick: {
        component: "Select",
        label: "Pick",
        value: at,
        options: [{ label: "Hall", value: "hall" }],
      },
      type: { component: "TextField", label: "Or type", value: at },
    }),
  );
  const field = await screen.findByLabelText<HTMLInputElement>("Or type");
  await act(async () => {
    fireEvent.change(field, { target: { value: "att" } });
  });
  expect(field.value).toBe("att");
});

test("an answered card stays in sight, switched off, with what was entered", async () => {
  const { change, view } = show(form, {
    readEnteredValues: () => ({ form: { name: "Ada", quiet: true } }),
  });
  const name = await screen.findByLabelText<HTMLInputElement>("Name");
  expect(name.value).toBe("Ada");
  change({ state: "answered" });
  expect(name.disabled).toBe(true);
  expect(view.container.querySelector("[inert]")?.contains(name)).toBe(true);

  change({ state: "open", refusal: "Try again." });
  expect(name.disabled).toBe(false);
  expect(view.container.querySelector("[inert]")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe("Try again.");
});

test("a timer stays live in an answered card", async () => {
  const messages = card({
    root: { component: "Column", children: ["timer", "send"] },
    timer: {
      component: "TimerCard",
      "@catalogId": cardsCatalogId,
      timer_id: "t1",
    },
    send: {
      component: "Button",
      child: "sendText",
      action: { event: { name: "save" } },
    },
    sendText: { component: "Text", text: "Send" },
  });
  const parts = {
    householdCard: ({ locked }: { locked: boolean }) => (
      <button type="button" disabled={locked}>
        Pause
      </button>
    ),
  };
  render(
    <ReducedMotionProvider reduced>
      <CardHost parts={parts}>
        <ComposedCard messages={messages} state="answered" />
      </CardHost>
    </ReducedMotionProvider>,
  );
  const pause = await screen.findByRole<HTMLButtonElement>("button", {
    name: "Pause",
  });
  expect(pause.disabled).toBe(false);
  expect(pause.closest("[inert]")).toBeNull();
  const send = screen.getByRole("button", { name: "Send" });
  expect(send.closest("[inert]")).toBeTruthy();
});

test("words show as plain characters", async () => {
  const words = "<b>bold</b> **strong** [x](http://y) javascript:alert(1)";
  const { view } = show(card({ root: { component: "Text", text: words } }));
  expect(await screen.findByText(words)).toBeTruthy();
  expect(view.container.querySelector("b, strong, a")).toBeNull();
});

test("media loads only from http and https", async () => {
  const image = (url: string) => ({
    component: "Image",
    url,
    description: `Picture ${url}`,
  });
  const { view } = show(
    card({
      root: { component: "Column", children: ["a", "b", "c", "d", "sound"] },
      a: image("https://example.com/a.png"),
      b: image("javascript:alert(1)"),
      c: image("data:image/png;base64,AAAA"),
      d: image("http://ipc.localhost/command"),
      sound: { component: "AudioPlayer", url: "file:///etc/passwd" },
    }),
  );
  await waitFor(() =>
    expect(view.container.querySelectorAll("img")).toHaveLength(1),
  );
  expect(view.container.querySelector("img")?.src).toBe(
    "https://example.com/a.png",
  );
  expect(view.container.querySelector("audio")).toBeNull();
});

test("openUrl acts only on a press, and only for http and https", async () => {
  const open = (url: unknown) => ({
    functionCall: { "@call": "openUrl", catalogId: basicId, args: { url } },
  });
  const button = (action: unknown) => ({
    component: "Button",
    child: "words",
    action,
  });
  const onAnswer = vi.fn();
  // A browser that still counts an earlier press: drawing must open nothing.
  pressed(true);
  const { openUrl } = show(
    card(
      {
        root: { component: "Column", children: ["text", "good", "bad"] },
        text: {
          component: "Text",
          text: {
            "@call": "formatString",
            catalogId: basicId,
            args: {
              // biome-ignore lint/suspicious/noTemplateCurlyInString: the text A2UI reads
              value: "Hello ${openUrl(url:'https://example.com/drawn')}",
            },
          },
        },
        good: button(open("https://example.com/page")),
        bad: button(open({ "@path": "/address" })),
        words: { component: "Text", text: "Open" },
      },
      { address: "javascript:alert(1)" },
    ),
    { onAnswer },
  );
  const [good, bad] = await screen.findAllByRole("button", { name: "Open" });
  expect(openUrl).not.toHaveBeenCalled();

  pressed(false);
  await act(async () => {
    good?.click();
  });
  expect(openUrl).not.toHaveBeenCalled();

  pressed(true);
  await act(async () => {
    good?.click();
    bad?.click();
  });
  expect(openUrl.mock.calls).toEqual([["https://example.com/page"]]);
  // It is no answer: the card stays on.
  expect(onAnswer).not.toHaveBeenCalled();
});

test("a card that cannot be drawn shows one line", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  show(card({ root: { component: "Nothing" } }));
  expect(await screen.findByText("This card could not be shown.")).toBeTruthy();
});
