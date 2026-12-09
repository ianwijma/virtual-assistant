import { expect, test } from "vitest";
import { type Route, type StartInput, startRoute } from "./startRoute";

const base: StartInput = {
  signedIn: false,
  admin: "unchecked",
  setupNeeded: false,
  mailAccountSet: false,
  defaultAssistantExists: false,
};
const signed: StartInput = {
  ...base,
  signedIn: true,
  admin: "admin",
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
    "signed in, not checked",
    { ...signed, admin: "unchecked" },
    { screen: "check" },
  ],
  [
    "signed in, denied",
    { ...signed, admin: "denied", location: "people" },
    { screen: "refused" },
  ],
  [
    "signed in, no answer",
    { ...signed, admin: "unreachable", location: "people" },
    { screen: "offline" },
  ],
  [
    "returning admin, set-up unfinished, nothing stored",
    { ...signed, setupNeeded: true, defaultAssistantExists: false },
    { screen: "setup", step: 3 },
  ],
  [
    "returning admin, set-up unfinished, no assistant yet, stored people",
    { ...signed, defaultAssistantExists: false, location: "people" },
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
    "signed in, assistant exists, stored speech step",
    { ...signed, location: "setup/speech" },
    { screen: "setup", step: 5 },
  ],
  [
    "signed in, assistant exists, stale earlier step",
    { ...signed, location: "setup/household" },
    { screen: "people" },
  ],
  ["signed in admin, nothing stored", signed, { screen: "people" }],
  [
    "signed in admin, stored people",
    { ...signed, location: "people" },
    { screen: "people" },
  ],
  [
    "signed in admin, stored person",
    { ...signed, location: "people/abc" },
    { screen: "person", id: "abc" },
  ],
  [
    "signed in admin, stored features page",
    { ...signed, location: "features/routing" },
    { screen: "feature", name: "routing" },
  ],
];

test.each(cases)("start route: %s", (_name, input, route) => {
  expect(startRoute(input)).toEqual(route);
});
