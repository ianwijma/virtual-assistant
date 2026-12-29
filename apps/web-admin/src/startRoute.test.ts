import { expect, test } from "vitest";
import { type Route, type StartInput, startRoute } from "./startRoute";

const base: StartInput = {
  signedIn: false,
  setupNeeded: false,
  mailAccountSet: false,
  defaultAssistantExists: false,
};
const signed: StartInput = {
  ...base,
  signedIn: true,
  role: "admin",
  person: "p1",
  defaultAssistantExists: true,
};

const cases: [string, StartInput, Route][] = [
  ["fresh server", { ...base, setupNeeded: true }, { screen: "welcome" }],
  [
    "unsigned, mail set, stored email step",
    {
      ...base,
      setupNeeded: true,
      mailAccountSet: true,
      location: "setup/email",
    },
    { screen: "setup", step: 2 },
  ],
  [
    "unsigned, mail not set, stored email step",
    { ...base, setupNeeded: true, location: "setup/email" },
    { screen: "setup", step: 1 },
  ],
  [
    "unsigned, mail set, stored mail step (to correct it)",
    {
      ...base,
      setupNeeded: true,
      mailAccountSet: true,
      location: "setup/mail_account",
    },
    { screen: "setup", step: 1 },
  ],
  [
    "unsigned, stored later step is stale",
    { ...base, setupNeeded: true, location: "setup/household" },
    { screen: "welcome" },
  ],
  ["unsigned, set up", base, { screen: "signin" }],
  [
    "unsigned, at the address of a device",
    { ...base, address: "/devices/d1" },
    { screen: "signin" },
  ],
  [
    "signed in member",
    { ...signed, role: "member", address: "/" },
    { screen: "panel" },
  ],
  [
    "signed in member, set-up unfinished",
    { ...signed, role: "member", setupNeeded: true },
    { screen: "panel" },
  ],
  [
    "member signed in through a stale set-up wizard",
    {
      ...signed,
      role: "member",
      setupNeeded: true,
      defaultAssistantExists: false,
      location: "setup/email",
    },
    { screen: "panel" },
  ],
  [
    "household device: no person, no role",
    { ...signed, role: undefined, person: undefined },
    { screen: "no_person" },
  ],
  [
    "member role without a person",
    { ...signed, role: "member", person: undefined },
    { screen: "no_person" },
  ],
  [
    "returning admin, set-up unfinished, nothing stored",
    { ...signed, setupNeeded: true, defaultAssistantExists: false },
    { screen: "setup", step: 3 },
  ],
  [
    "returning admin, set-up unfinished, at the address of a page",
    { ...signed, defaultAssistantExists: false, address: "/people" },
    { screen: "setup", step: 3 },
  ],
  [
    "signed in, set-up unfinished, stored provider step",
    {
      ...signed,
      setupNeeded: true,
      defaultAssistantExists: false,
      location: "setup/ai_provider",
    },
    { screen: "setup", step: 4 },
  ],
  [
    "signed in, no assistant, stored speech step",
    {
      ...signed,
      setupNeeded: true,
      defaultAssistantExists: false,
      location: "setup/speech",
    },
    { screen: "setup", step: 4 },
  ],
  [
    "signed in, assistant exists, stored speech step goes before an address",
    { ...signed, location: "setup/speech", address: "/feedback" },
    { screen: "setup", step: 5 },
  ],
  [
    "signed in, assistant exists, stale earlier step",
    { ...signed, location: "setup/household" },
    { screen: "panel" },
  ],
  ["signed in admin, nothing stored", signed, { screen: "panel" }],
  [
    "signed in admin at the server's own address, stored person",
    { ...signed, location: "people/abc", address: "/" },
    { screen: "panel", place: { page: "people", item: "abc" } },
  ],
  [
    "signed in admin, the address goes before what is stored",
    { ...signed, location: "people/abc", address: "/ai-tools" },
    { screen: "panel", place: { page: "ai-tools" } },
  ],
];

test.each(cases)("start route: %s", (_name, input, route) => {
  expect(startRoute(input)).toEqual(route);
});
