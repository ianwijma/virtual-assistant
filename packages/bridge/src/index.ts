// The TypeScript side of the bridge. The adapters are separate entry points
// (`/tauri`, `/worker`, `/mock`), so an app only bundles the one it uses.
export type { Bridge, Transport } from "./bridge";
export { createBridge } from "./bridge";
export { browserKey } from "./browserKey";
export type * from "./types/protocol";
export { referenceConversation } from "./types/reference-conversation";
