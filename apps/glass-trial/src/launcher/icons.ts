// The few icons the fake rows use, so a build carries only these.
import {
  Alarm,
  AppWindow,
  Bell,
  BookmarkSimple,
  CalendarBlank,
  ChatCircle,
  Clipboard,
  DownloadSimple,
  FileText,
  ForkKnife,
  Image,
  Lightbulb,
  ListChecks,
  MusicNotes,
  Note,
  SpeakerHigh,
  Timer,
  User,
} from "@heem/assets/icons";
import type { ComponentType } from "react";
import type { IconName } from "./data";

export const ICON_MAP: Record<IconName, ComponentType> = {
  Alarm,
  AppWindow,
  Bell,
  BookmarkSimple,
  CalendarBlank,
  ChatCircle,
  Clipboard,
  DownloadSimple,
  FileText,
  ForkKnife,
  Image,
  Lightbulb,
  ListChecks,
  MusicNotes,
  Note,
  SpeakerHigh,
  Timer,
  User,
};
