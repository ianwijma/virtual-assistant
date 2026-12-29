import type { AiProvidersApi } from "../pages/ai/api";
import type { SpeechApi } from "../pages/speech/api";

// A member's assistant page asks neither AI providers nor speech (the server
// refuses them) and hides those fields. These fill the props: they list
// nothing, and everything else throws.

const NOT_FOR_A_MEMBER = "A member's page does not use this.";

function refuse(): Promise<never> {
  return Promise.reject(new Error(NOT_FOR_A_MEMBER));
}

export function createMemberAiProvidersApi(): AiProvidersApi {
  return {
    list: async () => [],
    models: async () => [],
    saveKey: refuse,
    saveAddress: refuse,
    signIn: refuse,
    signOut: refuse,
    backgroundModel: refuse,
    setBackgroundModel: refuse,
    clearBackgroundModel: refuse,
  };
}

export function createMemberSpeechApi(): SpeechApi {
  return {
    voiceList: async () => ({ voices: [], companies: [], writers: [] }),
    saveCompanyKey: refuse,
    favourites: async () => [],
    addFavourite: refuse,
    removeFavourite: refuse,
    settings: refuse,
    saveSettings: refuse,
    devices: async () => [],
    saveDevice: refuse,
    testSpeechToText: refuse,
    testVoice: refuse,
    tryWakePhrase: refuse,
    testWakeWord: refuse,
    onConnectionLost: () => () => {},
  };
}
