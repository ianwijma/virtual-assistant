// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { atFoot, stillFollows, watchChanges, watchReader } from "./follow";

describe("stillFollows", () => {
  const grown = { scrollTop: 600, scrollHeight: 1028, clientHeight: 400 };

  it("goes on when a card grew after the thread's own scroll", () => {
    expect(stillFollows(true, 600, grown, false)).toBe(true);
  });

  it("goes on when the layout, not the reader, pulled the thread up", () => {
    const pulledUp = { scrollTop: 0, scrollHeight: 446, clientHeight: 400 };
    expect(stillFollows(true, 18, pulledUp, false)).toBe(true);
  });

  it("ends when the reader scrolls up, and stays so while a card grows", () => {
    expect(stillFollows(true, 640, grown, true)).toBe(false);
    expect(stillFollows(false, 600, grown, false)).toBe(false);
  });
});

describe("watchReader", () => {
  let stop = () => {};
  afterEach(() => {
    stop();
    vi.useRealTimers();
    document.body.replaceChildren();
  });

  const watch = () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    const scroller = document.createElement("div");
    scroller.innerHTML =
      "<button>Save</button><input><input type=checkbox><input type=radio>";
    document.body.append(scroller);
    const reader = watchReader(scroller);
    stop = reader.stop;
    const find = (name: string) => scroller.querySelector(name) as HTMLElement;
    return {
      scroller,
      reader,
      save: find("button"),
      field: find("input"),
      tick: find("[type=checkbox]"),
      radio: find("[type=radio]"),
    };
  };
  const key = (target: Element, name: string, shiftKey = false) =>
    target.dispatchEvent(
      new KeyboardEvent("keydown", { key: name, shiftKey, bubbles: true }),
    );

  it("knows the wheel, a touch and the keys, for a short time", () => {
    const { scroller, reader, tick, radio } = watch();
    const acts = [
      () => key(tick, "Home"),
      () => key(radio, "PageUp"),
      () => scroller.dispatchEvent(new WheelEvent("wheel", { deltaY: -40 })),
      () => scroller.dispatchEvent(new Event("touchmove")),
      () => key(document.body, "PageUp"),
      () => key(document.body, "Tab", true),
    ];
    for (const act of acts) {
      expect(reader.moves()).toBe(false);
      act();
      expect(reader.moves()).toBe(true);
      vi.advanceTimersByTime(1000);
    }
  });

  it("counts a drag only while the pointer is held", () => {
    const { reader, save } = watch();
    save.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
    expect(reader.moves()).toBe(true);
    save.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }));
    expect(reader.moves()).toBe(false);
  });

  it("does not take a press of Save, or keys in a field, for a scroll", () => {
    const { reader, save, field, scroller } = watch();
    save.click();
    key(save, "Enter");
    key(save, " ");
    key(field, "ArrowUp");
    scroller.dispatchEvent(new WheelEvent("wheel", { deltaY: 40 }));
    expect(reader.moves()).toBe(false);
  });
});

describe("watchChanges", () => {
  const frames = async (count: number) => {
    for (let n = 0; n < count; n += 1) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
  };

  it("knows a change of the thread for a few frames, and nothing else", async () => {
    const scroller = document.createElement("div");
    scroller.innerHTML = "<p>2:38 left</p>";
    const line = scroller.firstElementChild as HTMLElement;
    const changes = watchChanges(scroller, () => {});
    expect(changes.justChanged()).toBe(false);

    const acts = [
      () => line.setAttribute("inert", ""),
      () => line.append(document.createElement("b")),
      () => Object.defineProperty(scroller, "scrollHeight", { value: 500 }),
    ];
    for (const act of acts) {
      act();
      await Promise.resolve();
      expect(changes.justChanged()).toBe(true);
      await frames(4);
      expect(changes.justChanged()).toBe(false);
    }

    // The second that passes, and the thread's own fade.
    (line.firstChild as Text).data = "2:37 left";
    scroller.className = "fade";
    await Promise.resolve();
    expect(changes.justChanged()).toBe(false);
    changes.stop();
  });
});

describe("atFoot", () => {
  it("is true at the foot, also within a rounding pixel", () => {
    expect(
      atFoot({ scrollTop: 600, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(true);
    expect(
      atFoot({ scrollTop: 598.5, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(true);
  });

  it("is false when the reader scrolled up", () => {
    expect(
      atFoot({ scrollTop: 300, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(false);
  });

  it("is true when nothing scrolls", () => {
    expect(atFoot({ scrollTop: 0, scrollHeight: 300, clientHeight: 300 })).toBe(
      true,
    );
  });
});
