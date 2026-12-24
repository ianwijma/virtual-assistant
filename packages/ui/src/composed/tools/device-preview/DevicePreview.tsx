import {
  type CSSProperties,
  createContext,
  type HTMLAttributes,
  type ReactNode,
  useContext,
} from "react";
import { cx } from "../../../core/shared/hooks";
import { onAccentCss } from "../../../core/shared/on-accent";
import {
  Backdrop,
  Glass as CoreGlass,
  type GlassProps,
} from "../../../core/surface/Surface";
import { accentTextCss } from "../colour-wheel/accent-text";

/** Where glass cannot be blurred, the drawings take the flat or the solid ground. */
export type DevicePreviewFallback = GlassProps["fallback"];

const FallbackContext = createContext<DevicePreviewFallback>(undefined);

// The glass of the drawings follows the fallback of the preview.
function Glass(props: GlassProps) {
  return <CoreGlass fallback={useContext(FallbackContext)} {...props} />;
}

// A stand-in for the photo wallpaper under the desktop: the pages' own colours.
const wallpaperGround: CSSProperties = {
  background: [
    "radial-gradient(40% 50% at 20% 30%, #f6c98a 0, transparent 70%)",
    "radial-gradient(45% 55% at 80% 20%, #7fb5d8 0, transparent 70%)",
    "radial-gradient(60% 60% at 60% 95%, #4f7a5a 0, transparent 70%)",
    "#c9b9a4",
  ].join(", "),
};

export type DeviceKind = "phone" | "tablet" | "desktop" | "admin";

const deviceNames: Record<DeviceKind, string> = {
  phone: "Phone",
  tablet: "Tablet",
  desktop: "Desktop",
  admin: "Admin panel",
};

/** The four drawings, in the order of the row of four. */
export const allDevices: DeviceKind[] = ["phone", "tablet", "desktop", "admin"];

// The drawings are pictures, not controls: calm, no motion, no focus. One size
// for every place (the phone 72 x 128, the others 128 x 92), and none for
// density: a picture does not change with it.

// A line of text: s-1 high, text-3; the dark one text-2.
function Line({
  dark = false,
  width,
  grow = false,
}: {
  dark?: boolean;
  /** Short is 55% of the line, medium 80%. */
  width?: "short" | "medium";
  /** In a row beside a toggle: takes the room that is left. */
  grow?: boolean;
}) {
  return (
    <i
      className={cx(
        "block h-1 rounded-full",
        dark ? "bg-text-2" : "bg-text-3",
        width === "short" && "w-[55%]",
        width === "medium" && "w-[80%]",
        grow && "flex-1",
      )}
    />
  );
}

// The primary button, s-3 high, in the accent.
function Button({ className }: { className?: string }) {
  return (
    <i className={cx("block h-3 w-[40px] rounded-xs bg-accent", className)} />
  );
}

function Toggle() {
  return <i className="block h-2 w-4 flex-none rounded-full bg-accent" />;
}

// The chosen row, in the soft accent.
function ChosenRow() {
  return <i className="block h-2 rounded-xs bg-accent-soft" />;
}

function LineRow() {
  return (
    <div className="flex items-center justify-between gap-2">
      <Line grow />
      <Toggle />
    </div>
  );
}

function Clock() {
  return (
    <i className="absolute top-2 left-3 block h-2 w-8 rounded-xs bg-text opacity-75" />
  );
}

// Glass inside a drawing has the small corner and the small shadow.
const drawnGlass =
  "absolute rounded-sm! [box-shadow:var(--shadow-1),inset_0_1px_0_var(--glass-edge)]!";

const card = "flex flex-col gap-1 p-2";

function Card({
  className,
  children,
}: {
  className: string;
  children: ReactNode;
}) {
  return <Glass className={cx(drawnGlass, card, className)}>{children}</Glass>;
}

function TitleCard({ className }: { className: string }) {
  return (
    <Card className={className}>
      <Line dark width="medium" />
      <Line width="short" />
      <Button className="mt-1 w-full" />
    </Card>
  );
}

function Phone() {
  const tab = "block size-2 rounded-xs bg-text-3";
  return (
    <>
      <Clock />
      <TitleCard className="top-5 right-2 left-2" />
      <Card className="right-2 bottom-[calc(var(--s-5)+var(--s-1)+var(--s-2))] left-2 flex-row! items-center gap-2!">
        <Line width="medium" grow />
        <Toggle />
      </Card>
      {/* The tab bar: stubs, the open one in the accent with ONE accent line under it. */}
      <Glass
        thick
        className={cx(
          drawnGlass,
          "right-1 bottom-1 left-1 flex h-5 items-start justify-around px-1 pt-1",
        )}
      >
        <i className="block size-2 rounded-xs bg-accent" />
        <i className={tab} />
        <i className={tab} />
        <i className={tab} />
        <i className="absolute bottom-[3px] left-[calc(var(--s-1)+(100%-var(--s-2))/8-var(--s-1))] block h-[2px] w-2 rounded-full bg-accent" />
      </Glass>
    </>
  );
}

function Tablet() {
  return (
    <>
      <Clock />
      <TitleCard className="top-6 left-3 w-[62px]" />
      <Card className="top-6 right-3 w-[36px]">
        <LineRow />
        <LineRow />
      </Card>
      <Glass
        className={cx(drawnGlass, "right-2 bottom-2 left-2 h-3 rounded-full!")}
      />
    </>
  );
}

function Desktop() {
  return (
    <Glass
      thick
      className={cx(drawnGlass, card, "top-3 right-4 bottom-3 left-4")}
    >
      <i className="block h-3 rounded-full bg-control" />
      <ChosenRow />
      <Line width="medium" />
      <Button className="mt-auto" />
    </Glass>
  );
}

function Admin() {
  const column =
    "absolute top-1 bottom-1 flex flex-col gap-1 rounded-xs bg-surface px-1 py-2";
  return (
    <>
      <Glass
        className={cx(
          drawnGlass,
          "top-1 bottom-1 left-1 flex w-6 flex-col gap-1 px-1 py-2",
        )}
      >
        <ChosenRow />
        <Line width="short" />
        <Line width="short" />
      </Glass>
      <div className={cx(column, "left-[calc(var(--s-1)*2+var(--s-6))] w-8")}>
        <ChosenRow />
        <Line width="medium" />
        <Line width="medium" />
      </div>
      <div
        className={cx(
          column,
          "right-1 left-[calc(var(--s-1)*3+var(--s-6)+var(--s-8))] p-2!",
        )}
      >
        <Line dark width="short" />
        <LineRow />
        <Button className="mt-auto w-full" />
      </div>
    </>
  );
}

const drawings: Record<DeviceKind, () => ReactNode> = {
  phone: Phone,
  tablet: Tablet,
  desktop: Desktop,
  admin: Admin,
};

const frame =
  "relative flex-none overflow-hidden [box-shadow:0_0_0_1px_var(--line)]";

/** One drawing, with no name: the stand-in of a screen in the chosen accent. */
export function DeviceDrawing({
  device,
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement> & { device: DeviceKind }) {
  const Drawing = drawings[device];
  const classes = cx(
    frame,
    device === "phone"
      ? "h-[128px] w-[72px] rounded-md"
      : "h-[92px] w-[128px] rounded-sm",
    className,
  );
  // The desktop stands on the wallpaper stand-in, the others on the backdrop.
  if (device === "desktop") {
    return (
      <div aria-hidden className={classes} style={wallpaperGround} {...rest}>
        <Drawing />
      </div>
    );
  }
  return (
    <Backdrop aria-hidden className={classes} {...rest}>
      <Drawing />
    </Backdrop>
  );
}

export type DevicePreviewAccent = {
  /** One of the accents by name, such as "tide" or "ember". */
  accent?: string;
  /** The two colours of an accent of one's own, as CSS colours. */
  colors?: [string, string];
  /** Forces light or dark on a ground of its own, to see both together. */
  mode?: "light" | "dark";
  /** Where glass cannot be blurred: the flat tint, or solid with a thin line. */
  fallback?: DevicePreviewFallback;
};

// The accent comes from the class, or the two colours of an own accent. The
// backdrop takes its colour from --backdrop-a.
function accentClasses({ accent, colors, mode }: DevicePreviewAccent) {
  return cx(
    accent && `accent-${accent}`,
    colors && "accent-own",
    mode && `${mode} rounded-lg bg-bg p-4 text-text`,
  );
}

function accentStyle({
  colors,
}: DevicePreviewAccent): CSSProperties | undefined {
  return colors
    ? ({
        "--accent": colors[0],
        "--accent-2": colors[1],
        "--on-accent": onAccentCss(colors[0]),
        "--accent-text": accentTextCss(colors[0]),
        "--backdrop-a": "var(--accent)",
      } as CSSProperties)
    : undefined;
}

export type DevicePreviewProps = HTMLAttributes<HTMLDivElement> &
  DevicePreviewAccent & {
    /** The drawings to show, in order. All four by default. */
    devices?: DeviceKind[];
    /** The drawings sit on their bottom line by default. */
    align?: "bottom" | "top";
  };

/** A row of drawings, each with its name under it. It wraps and keeps their size. */
export function DevicePreview({
  devices = allDevices,
  accent,
  colors,
  mode,
  fallback,
  align = "bottom",
  className,
  style,
  ...rest
}: DevicePreviewProps) {
  return (
    <FallbackContext.Provider value={fallback}>
      <div
        className={cx(
          "flex min-w-[0] flex-wrap gap-x-5 gap-y-4",
          align === "top" ? "items-start" : "items-end",
          accentClasses({ accent, colors, mode }),
          className,
        )}
        style={{ ...accentStyle({ colors }), ...style }}
        {...rest}
      >
        {devices.map((device) => (
          <figure
            key={device}
            className="m-[0] flex flex-col items-center gap-1"
          >
            <DeviceDrawing device={device} />
            <figcaption className="type-caption text-text-2 normal-case">
              {deviceNames[device]}
            </figcaption>
          </figure>
        ))}
      </div>
    </FallbackContext.Provider>
  );
}

export type DevicePreviewOneProps = HTMLAttributes<HTMLDivElement> &
  DevicePreviewAccent & {
    device: DeviceKind;
    /** The bold first line, such as "This phone". */
    title: ReactNode;
    /** The words under it. */
    children?: ReactNode;
  };

/** One device, with words beside it. The drawing has the same size as in the row. */
export function DevicePreviewOne({
  device,
  title,
  children,
  accent,
  colors,
  mode,
  fallback,
  className,
  style,
  ...rest
}: DevicePreviewOneProps) {
  return (
    <FallbackContext.Provider value={fallback}>
      <div
        className={cx(
          "flex min-w-[0] items-center gap-3",
          accentClasses({ accent, colors, mode }),
          className,
        )}
        style={{ ...accentStyle({ colors }), ...style }}
        {...rest}
      >
        <DeviceDrawing device={device} />
        <span className="type-label flex min-w-[0] flex-col gap-1 text-text-2">
          <b className="text-text [font-weight:600]">{title}</b>
          {children ? <span>{children}</span> : null}
        </span>
      </div>
    </FallbackContext.Provider>
  );
}
