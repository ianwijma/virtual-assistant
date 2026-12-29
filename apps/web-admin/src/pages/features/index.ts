import {
  Archive,
  Bell,
  Bug,
  ChatsCircle,
  Clipboard,
  CloudSun,
  EnvelopeSimple,
  Gauge,
  House,
  Images,
  ListChecks,
  type Icon as PhosphorIcon,
  SignIn,
  Timer,
} from "@heem/assets/icons";
import type { ComponentType } from "react";
import { BackupsPage } from "./BackupsPage";
import { ClipboardPage } from "./ClipboardPage";
import { ConversationsPage } from "./ConversationsPage";
import { EmailPage } from "./EmailPage";
import type { PageProps } from "./FeaturePage";
import { FeedbackPage } from "./FeedbackPage";
import type { FeaturesInterface } from "./features";
import { GoogleSignInPage } from "./GoogleSignInPage";
import { HomePage } from "./HomePage";
import { ListsPage } from "./ListsPage";
import { LiveInformationPage } from "./LiveInformationPage";
import { RoutingPage } from "./RoutingPage";
import { TimersPage } from "./TimersPage";
import { UsagePage } from "./UsagePage";
import { WallpapersPage } from "./WallpapersPage";

export {
  createFakeFeaturesInterface,
  type FeaturesInterface,
} from "./features";
export { createServerFeaturesInterface } from "./serverFeatures";

/** The pages the admin panel shows today; the rest wait until they are on the real server. */
const SHOWN_FEATURE_PAGES = [
  "household",
  "conversations",
  "routing",
  "feedback",
  "wallpapers",
  "backups",
  "timers",
  "lists",
  "email",
  "clipboard",
  "live-information",
  "usage",
  "google-sign-in",
];

export type FeaturePageEntry = {
  /** The page's key, as in a kept page location. */
  name: string;
  /** The destination's name in the side bar. */
  title: string;
  summary: string;
  icon: PhosphorIcon;
  Page: ComponentType<PageProps<FeaturesInterface>>;
};

/** The pages of the features, in the order of the admin panel. */
export const FEATURE_PAGES: FeaturePageEntry[] = [
  {
    name: "household",
    title: "Household",
    summary: "The time at home, and how assistants talk.",
    icon: House,
    Page: HomePage,
  },
  {
    name: "conversations",
    title: "Conversations",
    summary: "How a conversation goes on and ends.",
    icon: ChatsCircle,
    Page: ConversationsPage,
  },
  {
    name: "routing",
    title: "Notifications",
    summary: "Where each person's notifications go.",
    icon: Bell,
    Page: RoutingPage,
  },
  {
    name: "feedback",
    title: "Feedback",
    summary: "Reports people sent, ready for GitHub.",
    icon: Bug,
    Page: FeedbackPage,
  },
  {
    name: "wallpapers",
    title: "Wallpapers",
    summary: "Galleries and the devices that show them.",
    icon: Images,
    Page: WallpapersPage,
  },
  {
    name: "backups",
    title: "Backups",
    summary: "Copies made before updates.",
    icon: Archive,
    Page: BackupsPage,
  },
  {
    name: "timers",
    title: "Timers",
    summary: "The timers, alarms and reminders that are set.",
    icon: Timer,
    Page: TimersPage,
  },
  {
    name: "lists",
    title: "Lists",
    summary: "The household's lists.",
    icon: ListChecks,
    Page: ListsPage,
  },
  {
    name: "email",
    title: "Email",
    summary: "The mailboxes Heem watches for new emails.",
    icon: EnvelopeSimple,
    Page: EmailPage,
  },
  {
    name: "clipboard",
    title: "Clipboard",
    summary: "How long the clipboard history is kept.",
    icon: Clipboard,
    Page: ClipboardPage,
  },
  {
    name: "live-information",
    title: "Live information",
    summary: "Where the web search and the weather come from.",
    icon: CloudSun,
    Page: LiveInformationPage,
  },
  {
    name: "usage",
    title: "Usage",
    summary: "How much of each outside service is used.",
    icon: Gauge,
    Page: UsagePage,
  },
  {
    name: "google-sign-in",
    title: "Google sign-in",
    summary: "Signing in to Heem with a Google account.",
    icon: SignIn,
    Page: GoogleSignInPage,
  },
];

/** The pages the admin panel shows today, in the same order. */
export const SHOWN_PAGES: FeaturePageEntry[] = FEATURE_PAGES.filter((page) =>
  SHOWN_FEATURE_PAGES.includes(page.name),
);
