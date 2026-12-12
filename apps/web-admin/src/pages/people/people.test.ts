import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { createPeopleApi } from "./index";
import { ownColoursAfter } from "./PersonAccentPage";

/** A bridge that records the requests and answers each with the next reply. */
function fakeBridge(replies: { type: string; body: unknown }[]) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return replies.shift();
    },
  } as unknown as Bridge;
  return { bridge, sent };
}

const options = { credential: () => undefined };

describe("the people api", () => {
  it("invite sends people.invite and gives the new person", async () => {
    const { bridge, sent } = fakeBridge([
      { type: "people.invited", body: { person: "p1" } },
    ]);
    const person = await createPeopleApi(bridge, options).invite(
      "sam@home.example",
      "member",
    );
    expect(person).toBe("p1");
    expect(sent).toEqual([
      {
        type: "people.invite",
        body: { email: "sam@home.example", role: "member" },
      },
    ]);
  });

  it("writeAccent sends the four hex colours and reads them back", async () => {
    const colours = {
      first: { light: "#0f7b8a", dark: "#2a9db0" },
      second: { light: "#f2c14e", dark: "#f0c987" },
    };
    const { bridge, sent } = fakeBridge([
      { type: "settings.written", body: { denied: [] } },
      {
        type: "settings.values",
        body: {
          values: [
            {
              setting_key: "accent",
              value: {
                accent_name: "own",
                accent_own_first_light_colour: "#0f7b8a",
                accent_own_first_dark_colour: "#2a9db0",
                accent_own_second_light_colour: "#f2c14e",
                accent_own_second_dark_colour: "#f0c987",
              },
            },
          ],
        },
      },
    ]);
    const api = createPeopleApi(bridge, options);
    await api.writeAccent("p1", { name: "own", colours });
    expect(sent[0].body).toMatchObject({
      values: [
        {
          setting_key: "accent",
          value: {
            accent_name: "own",
            accent_own_first_light_colour: "#0f7b8a",
            accent_own_first_dark_colour: "#2a9db0",
            accent_own_second_light_colour: "#f2c14e",
            accent_own_second_dark_colour: "#f0c987",
          },
        },
      ],
    });
    expect(JSON.stringify(sent[0].body)).not.toContain("_first_colour");
    expect(await api.readAccent("p1")).toEqual({ name: "own", colours });
  });

  it("readAccent reads stored hex in lower case", async () => {
    const { bridge } = fakeBridge([
      {
        type: "settings.values",
        body: {
          values: [
            {
              setting_key: "accent",
              value: {
                accent_name: "own",
                accent_own_first_light_colour: "#0F7B8A",
                accent_own_first_dark_colour: "#2A9DB0",
                accent_own_second_light_colour: "#F2C14E",
                accent_own_second_dark_colour: "#F0C987",
              },
            },
          ],
        },
      },
    ]);
    expect(await createPeopleApi(bridge, options).readAccent("p1")).toEqual({
      name: "own",
      colours: {
        first: { light: "#0f7b8a", dark: "#2a9db0" },
        second: { light: "#f2c14e", dark: "#f0c987" },
      },
    });
  });

  it("the wheel keeps the stored colour of a handle that did not move", () => {
    const current = {
      first: { light: "#111111", dark: "#222222" },
      second: { light: "#333333", dark: "#444444" },
    };
    const moved = ownColoursAfter(current, [10, 70], [10, 80]);
    expect(moved.first).toBe(current.first);
    expect(moved.second).not.toEqual(current.second);
  });

  it("throws a line when the server denies it", async () => {
    const { bridge } = fakeBridge([{ type: "permission.denied", body: {} }]);
    await expect(
      createPeopleApi(bridge, options).invite("sam@home.example", "member"),
    ).rejects.toThrow("Only an admin");
  });
});
