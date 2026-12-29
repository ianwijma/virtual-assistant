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

/** The first screen of a personal browser that home has signed in. */
export async function isSetUpAsPersonal(webApp: Page) {
  // With the person's name once they have one.
  await expect(webApp.getByText(/^Set up (for|as a personal)/)).toBeVisible();
  await expect(webApp.getByText("Connected.")).toBeVisible();
  await expect(heading(webApp, "Lovelace")).toBeVisible();
}

/** From the start of the set-up, as the admin's own device. */
export async function setUpAsPersonal(
  webApp: Page,
  server: TestServer,
  deviceName: string,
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
  await webApp.getByLabel("Device name").fill(deviceName);
  await next(webApp);
  await isSetUpAsPersonal(webApp);
}
