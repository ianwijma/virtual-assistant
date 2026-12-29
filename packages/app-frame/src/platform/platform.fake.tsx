import type { ReactNode } from "react";
import { PlatformProvider } from "./PlatformProvider";
import type { AppPlatform } from "./platform";

/** A device that offers these parts and nothing else, for the tests. */
export function fakePlatform(parts: Partial<AppPlatform> = {}): AppPlatform {
  return {
    isPhoneApp: false,
    canTalk: true,
    registrationForm: () => "desktop",
    capabilities: async () => ({ screen: true, text_input: true }),
    appSendsReceipts: false,
    openPage: async () => {},
    openCardPage: async () => {},
    reset: { begin: async () => {}, restart: async () => {} },
    ...parts,
  };
}

/** The `wrapper` of a test that draws on such a device. */
export function onDevice(parts?: Partial<AppPlatform>) {
  const platform = fakePlatform(parts);
  return ({ children }: { children: ReactNode }) => (
    <PlatformProvider platform={platform}>{children}</PlatformProvider>
  );
}
