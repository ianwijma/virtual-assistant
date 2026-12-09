import {
  Archive,
  Bell,
  Bug,
  Clipboard,
  EnvelopeSimple,
  Images,
  ListChecks,
  type Icon as PhosphorIcon,
  Timer,
} from "@heem/assets/icons";
import type { ComponentType } from "react";
import { BackupsPage } from "./BackupsPage";
import { ClipboardPage } from "./ClipboardPage";
import { EmailPage } from "./EmailPage";
import { FeedbackPage } from "./FeedbackPage";
import type { FeaturesInterface } from "./features";
import { ListsPage } from "./ListsPage";
import { RoutingPage } from "./RoutingPage";
import { TimersPage } from "./TimersPage";
import { WallpapersPage } from "./WallpapersPage";

export {
  createFakeFeaturesInterface,
  type FeaturesInterface,
} from "./features";

export type FeaturePageEntry = {
  name: string;
  summary: string;
  icon: PhosphorIcon;
  Page: ComponentType<{ features: FeaturesInterface }>;
};

/** The pages of the features, in the order of the admin panel. */
export const FEATURE_PAGES: FeaturePageEntry[] = [
  {
    name: "routing",
    summary: "Where each person's notifications go.",
    icon: Bell,
    Page: RoutingPage,
  },
  {
    name: "feedback",
    summary: "Reports people sent, ready for GitHub.",
    icon: Bug,
    Page: FeedbackPage,
  },
  {
    name: "wallpapers",
    summary: "Galleries and the devices that show them.",
    icon: Images,
    Page: WallpapersPage,
  },
  {
    name: "backups",
    summary: "Copies made before updates.",
    icon: Archive,
    Page: BackupsPage,
  },
  {
    name: "timers",
    summary: "The household's timers and alarms.",
    icon: Timer,
    Page: TimersPage,
  },
  {
    name: "lists",
    summary: "The household's lists.",
    icon: ListChecks,
    Page: ListsPage,
  },
  {
    name: "email",
    summary: "The household mail account.",
    icon: EnvelopeSimple,
    Page: EmailPage,
  },
  {
    name: "clipboard",
    summary: "Household clipboard defaults.",
    icon: Clipboard,
    Page: ClipboardPage,
  },
];
