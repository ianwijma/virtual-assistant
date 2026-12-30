// The frame of the app: the menu, the pages and the set-up. Only the main page
// loads this. A window of its own takes its parts from `./launcher`, `./cards`
// or `./assistant`, so that it does not load the whole frame.
export {
  AppFrame,
  type AppFrameProps,
  type PageLeave,
  startAppFrame,
} from "./AppFrame";
export type { NotificationFeed } from "./notifications/feed";
