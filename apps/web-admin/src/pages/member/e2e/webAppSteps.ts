/// <reference types="node" />
import { expect, type Page } from "@playwright/test";
import { ADMIN, next } from "./panelSteps";
import type { TestServer } from "./testServer";

/** The steps of the web app that the end-to-end specs share. */

export const heading = (page: Page, name: string) =>
  page.getByRole("heading", { name });

/** Where the household's address that `setUp` chooses has the web app. */
export const webAppAddress = (server: TestServer) =>
  `https://heem.invalid:${new URL(server.origin).port}/app/`;

/** An area in the side bar of a personal browser. */
export const area = (webApp: Page, name: string) =>
  webApp.getByRole("button", { name, exact: true });

/** On the banner that says that home cannot be reached. */
export const tryAgain = (webApp: Page) =>
  webApp.getByRole("button", { name: "Try again" });

/** The app's own screens, in a personal browser that home has signed in. */
export async function isSetUpAsPersonal(webApp: Page) {
  await expect(area(webApp, "Overview")).toBeVisible();
  // The wait line stands there until home has answered.
  await expect(webApp.getByRole("progressbar")).toHaveCount(0);
  await expect(tryAgain(webApp)).toHaveCount(0);
}

/** Go through the set-up as a household device, up to the waiting. */
export async function askToJoin(webApp: Page) {
  await webApp.getByRole("button", { name: "Get started" }).click();
  await webApp.getByText("Household", { exact: true }).click();
  await next(webApp);
  await expect(heading(webApp, "How do you want to join?")).toBeVisible();
  await next(webApp);
  await expect(heading(webApp, "Waiting for approval")).toBeVisible();
}

/** The last pane of the set-up: a new device of this name, in this room. */
export async function nameDevice(
  webApp: Page,
  deviceName: string,
  room?: string,
) {
  await expect(heading(webApp, "Name this device")).toBeVisible();
  await webApp.getByLabel("Device name").fill(deviceName);
  await webApp.getByRole("option", { name: /^Create new device/ }).click();
  if (room) await webApp.getByLabel("Room").fill(room);
  await next(webApp);
  await expect(heading(webApp, "Name this device")).toHaveCount(0);
}

/** Confirms one of the dangerous actions that the settings show. */
export async function confirmAction(
  webApp: Page,
  action: string,
  word: string,
) {
  await webApp.getByRole("button", { name: action }).click();
  await webApp.getByPlaceholder("Type it here").fill(word);
  await webApp.getByRole("button", { name: action }).click();
}

/**
 * From the start of the set-up, as the admin's own device: a new one, or with
 * `isKnown` the one that this browser was, which is filled in.
 */
export async function setUpAsPersonal(
  webApp: Page,
  server: TestServer,
  deviceName: string,
  { isKnown = false } = {},
) {
  await webApp.getByRole("button", { name: "Get started" }).click();
  await expect(
    webApp.getByText("Do others use this browser too?"),
  ).toBeVisible();
  await next(webApp);
  await webApp.getByLabel("Email").fill(ADMIN);
  const before = server.mail.countTo(ADMIN);
  await next(webApp);
  await expect(heading(webApp, "Enter your code")).toBeVisible();
  await webApp.getByRole("textbox", { name: "Code" }).focus();
  await webApp.keyboard.type(await server.mail.codeTo(ADMIN, before));
  await next(webApp);
  if (isKnown) {
    await expect(webApp.getByLabel("Device name")).toHaveValue(deviceName);
    await next(webApp);
  } else await nameDevice(webApp, deviceName);
  // The last step: home has no voice of the admin.
  await expect(webApp.getByText(/^Teach .* your voice$/)).toBeVisible();
  await webApp.getByText("Not now", { exact: true }).click();
  await isSetUpAsPersonal(webApp);
}
