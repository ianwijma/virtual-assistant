// The words and the icons of a composed card.

import {
  ArrowClockwise,
  ArrowLeft,
  ArrowRight,
  Bell,
  BellSlash,
  Calendar,
  CalendarBlank,
  Camera,
  Check,
  CreditCard,
  DotsThree,
  DotsThreeVertical,
  DownloadSimple,
  Envelope,
  Eye,
  EyeSlash,
  FastForward,
  Folder,
  Gear,
  Heart,
  HeartBreak,
  House,
  type Icon as IconShape,
  Image as ImageIcon,
  Info,
  List as ListIcon,
  Lock,
  LockOpen,
  MagnifyingGlass,
  MapPin,
  Paperclip,
  PaperPlaneTilt,
  Pause,
  PencilSimple,
  Phone,
  Play,
  Plus,
  Printer,
  Question,
  Rewind,
  ShareNetwork,
  ShoppingCart,
  SkipBack,
  SkipForward,
  SpeakerHigh,
  SpeakerLow,
  SpeakerNone,
  SpeakerSlash,
  Star,
  StarHalf,
  Stop,
  Trash,
  UploadSimple,
  User,
  UserCircle,
  Warning,
  WarningCircle,
  X,
} from "@heem/assets/icons";
import { createContext, useContext } from "react";
import { Icon } from "../../core/icon/Icon";
import { cx } from "../../core/shared/hooks";
import { plainText, type ViewProps } from "./drawing";

/** Words and icons in a button take the button's own type and colour. */
export const InsideButtonContext = createContext(false);

type TextValues = { text?: unknown; variant?: "caption" | "body" };

/** Words, exactly as they are: markdown and HTML show as plain characters. */
export function TextView({ props }: ViewProps<TextValues>) {
  const insideButton = useContext(InsideButtonContext);
  const wrap = "min-w-[0] whitespace-pre-wrap [overflow-wrap:anywhere]";
  if (insideButton)
    return <span className={wrap}>{plainText(props.text)}</span>;
  return (
    <p
      className={cx(
        "m-[0]",
        wrap,
        props.variant === "caption"
          ? "type-label text-text-2"
          : "type-body text-text",
      )}
    >
      {plainText(props.text)}
    </p>
  );
}

// The names of A2UI's basic catalogue, in our icons.
const icons: Record<string, IconShape> = {
  accountCircle: UserCircle,
  add: Plus,
  arrowBack: ArrowLeft,
  arrowForward: ArrowRight,
  attachFile: Paperclip,
  calendarToday: Calendar,
  call: Phone,
  camera: Camera,
  check: Check,
  close: X,
  delete: Trash,
  download: DownloadSimple,
  edit: PencilSimple,
  event: CalendarBlank,
  error: WarningCircle,
  fastForward: FastForward,
  favorite: Heart,
  favoriteOff: HeartBreak,
  folder: Folder,
  help: Question,
  home: House,
  info: Info,
  locationOn: MapPin,
  lock: Lock,
  lockOpen: LockOpen,
  mail: Envelope,
  menu: ListIcon,
  moreVert: DotsThreeVertical,
  moreHoriz: DotsThree,
  notificationsOff: BellSlash,
  notifications: Bell,
  pause: Pause,
  payment: CreditCard,
  person: User,
  phone: Phone,
  photo: ImageIcon,
  play: Play,
  print: Printer,
  refresh: ArrowClockwise,
  rewind: Rewind,
  search: MagnifyingGlass,
  send: PaperPlaneTilt,
  settings: Gear,
  share: ShareNetwork,
  shoppingCart: ShoppingCart,
  skipNext: SkipForward,
  skipPrevious: SkipBack,
  star: Star,
  starHalf: StarHalf,
  starOff: Star,
  stop: Stop,
  upload: UploadSimple,
  visibility: Eye,
  visibilityOff: EyeSlash,
  volumeDown: SpeakerLow,
  volumeMute: SpeakerNone,
  volumeOff: SpeakerSlash,
  volumeUp: SpeakerHigh,
  warning: Warning,
};

/** An icon's name as words, for a button that shows only an icon. */
export function iconWords(name: unknown): string {
  return typeof name === "string"
    ? name.replace(/[A-Z]/g, (letter) => ` ${letter.toLowerCase()}`)
    : "";
}

type IconValues = { name?: string | { svgPath?: unknown } };

export function IconView({ props }: ViewProps<IconValues>) {
  const { name } = props;
  if (name && typeof name === "object") {
    return (
      <svg
        viewBox="0 0 24 24"
        aria-hidden="true"
        className="block size-icon flex-none fill-current"
      >
        <path d={plainText(name.svgPath)} />
      </svg>
    );
  }
  const shape =
    name !== undefined && Object.hasOwn(icons, name) ? icons[name] : undefined;
  return shape ? <Icon icon={shape} /> : null;
}
