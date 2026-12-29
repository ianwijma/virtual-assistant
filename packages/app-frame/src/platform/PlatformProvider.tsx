import { createContext, type ReactNode, useContext } from "react";
import type { AppPlatform } from "./platform";

const PlatformContext = createContext<AppPlatform | undefined>(undefined);

export function PlatformProvider({
  platform,
  children,
}: {
  platform: AppPlatform;
  children: ReactNode;
}) {
  return (
    <PlatformContext.Provider value={platform}>
      {children}
    </PlatformContext.Provider>
  );
}

/** What the device around this page offers. */
export function usePlatform(): AppPlatform {
  const platform = useContext(PlatformContext);
  if (!platform) throw new Error("usePlatform needs a PlatformProvider");
  return platform;
}
