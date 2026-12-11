import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { createPeopleApi } from "./index";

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

  it("throws a line when the server denies it", async () => {
    const { bridge } = fakeBridge([{ type: "permission.denied", body: {} }]);
    await expect(
      createPeopleApi(bridge, options).invite("sam@home.example", "member"),
    ).rejects.toThrow("Only an admin");
  });
});
