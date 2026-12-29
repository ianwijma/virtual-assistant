import type {
  Bridge,
  GoogleSettings,
  GoogleSettingsTested,
} from "@heem/bridge";
import type { GoogleApp } from "./features";
import { bodyOf, sentenceOf } from "./serverLiveInformation";

function appOf(body: unknown): GoogleApp {
  const settings = body as GoogleSettings;
  return {
    clientId: settings.client_id ?? "",
    hasClientSecret: settings.has_client_secret,
    newClientSecret: "",
  };
}

/** The household's app at Google, on the real server. */
export function createGoogleApp(bridge: Bridge) {
  return {
    async loadGoogleApp(): Promise<GoogleApp> {
      const answer = await bridge.request("google_sign_in.settings_read", {});
      return appOf(bodyOf(answer, "google_sign_in.settings"));
    },
    async saveGoogleApp(draft: GoogleApp): Promise<GoogleApp> {
      const secret = draft.newClientSecret.trim();
      const answer = await bridge.request("google_sign_in.settings_write", {
        client_id: draft.clientId.trim() || null,
        ...(secret ? { client_secret: secret } : {}),
      });
      return appOf(bodyOf(answer, "google_sign_in.settings"));
    },
    async testGoogleApp() {
      const tested = bodyOf(
        await bridge.request("google_sign_in.test", {}),
        "google_sign_in.tested",
      ) as GoogleSettingsTested;
      return { works: tested.works, line: sentenceOf(tested.detail) };
    },
  };
}
