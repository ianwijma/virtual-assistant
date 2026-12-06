import { Warning } from "@heem/assets/icons";
import {
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useRef,
  useState,
} from "react";
import { NoteOk } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import {
  angleFromPoint,
  handleNudges,
  hueAfterKey,
  hueDistance,
  mainColour,
  secondColour,
  type WheelHandle,
} from "./colour-wheel";

// The two colours made from the hues, for the handles, the middle and the wells.
// (Made from the hue only: how light and how strong each is, is set here.)
function hueStyle(mainHue: number, secondHue: number): CSSProperties {
  return {
    "--c1": mainColour(mainHue),
    "--c2": secondColour(secondHue),
  } as CSSProperties;
}

// The ring is 176 across with 28 thick, the handle 32; compact 136, 22 and 26.
// They are local variables, as the toggle's are. A size given by the prop wins
// over the density.
const sizes = {
  density:
    "[--cw:176px] [--cw-ring:28px] [--cw-hdl:32px] " +
    "in-[.compact]:[--cw:136px] in-[.compact]:[--cw-ring:22px] in-[.compact]:[--cw-hdl:26px]",
  roomy: "[--cw:176px] [--cw-ring:28px] [--cw-hdl:32px]",
  compact: "[--cw:136px] [--cw-ring:22px] [--cw-hdl:26px]",
};

const handleNames: Record<WheelHandle, string> = {
  main: "Main colour",
  second: "Second colour",
};

// The ring of hues: the rainbow in oklch, cut out as a ring.
const ring =
  "absolute top-[0] left-[0] size-full rounded-full " +
  "[background:conic-gradient(in_oklch_longer_hue,oklch(.74_.16_0),oklch(.74_.16_0))] " +
  "[mask-image:radial-gradient(circle_closest-side,transparent_calc(100%-var(--cw-ring)),#000_calc(100%-var(--cw-ring)+1px))]";

// The handle sits on the ring: turned to its hue, moved out, turned back so
// its number stays upright.
const place =
  "[transform:rotate(var(--a))_translateY(calc((var(--cw)-var(--cw-ring))/-2))_rotate(calc(var(--a)*-1))]";

const handleBase =
  "absolute top-1/2 left-1/2 m-[0] grid cursor-grab touch-none place-items-center rounded-full " +
  "border-[3px] border-solid border-glass-solid p-[0] type-caption [font-weight:700] tracking-[0] " +
  "[margin:calc(var(--cw-hdl)/-2)_0_0_calc(var(--cw-hdl)/-2)] size-[var(--cw-hdl)] " +
  "[box-shadow:var(--shadow-2),0_0_0_1px_var(--line)] " +
  "[transition:transform_var(--t-fast)_var(--spring),box-shadow_var(--t-fast)_var(--ease)] " +
  "outline-solid outline-transparent outline-focus outline-offset-focus " +
  "hover:[box-shadow:var(--shadow-2),0_0_0_1px_var(--line),0_0_0_var(--focus-gap)_color-mix(in_srgb,var(--text)_18%,transparent)] " +
  "focus-visible:outline-accent";

const handleLook: Record<WheelHandle, string> = {
  main: "z-[1] bg-[var(--c1)] text-on-accent",
  second: "bg-[var(--c2)] text-[#14161A]",
};

// Lifted, a little larger, with the thick shadow.
const dragged =
  "z-[2] cursor-grabbing [box-shadow:var(--shadow-3),0_0_0_1px_var(--line)]! " +
  "[transform:rotate(var(--a))_translateY(calc((var(--cw)-var(--cw-ring))/-2))_rotate(calc(var(--a)*-1))_scale(1.18)]!";

export type ColourRingProps = {
  /** The hue of the main colour, 0 to 359 degrees. */
  mainHue: number;
  onMainHueChange?: (hue: number) => void;
  /** The hue of the second colour, 0 to 359 degrees. */
  secondHue: number;
  onSecondHueChange?: (hue: number) => void;
  /** One colour only: the second handle is gone and the middle is one colour. */
  oneColour?: boolean;
  /** The ring's size, whatever the density: 176 or 136 across. By default it follows the density. */
  size?: "roomy" | "compact";
  /** Draws the focus on this handle, as a still. A real focus draws it too. */
  focusedHandle?: WheelHandle;
  /** Draws this handle lifted, as a still. A real drag draws it too. */
  draggedHandle?: WheelHandle;
  /** Tells which handle has the focus, or `null` when none has. */
  onFocusedHandleChange?: (handle: WheelHandle | null) => void;
  className?: string;
};

/**
 * The ring of hues with its two handles and the pair as a swatch in the
 * middle. A handle is dragged round the ring, or moved with the arrow keys
 * (5 degrees, 20 with Shift) when it has the focus.
 */
export function ColourRing({
  mainHue,
  onMainHueChange,
  secondHue,
  onSecondHueChange,
  oneColour = false,
  size,
  focusedHandle,
  draggedHandle,
  onFocusedHandleChange,
  className,
}: ColourRingProps) {
  const stage = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState<WheelHandle | null>(null);
  const hues: Record<WheelHandle, number> = {
    main: mainHue,
    second: secondHue,
  };
  const changes: Record<WheelHandle, ((hue: number) => void) | undefined> = {
    main: onMainHueChange,
    second: onSecondHueChange,
  };
  const handles: WheelHandle[] = oneColour ? ["main"] : ["second", "main"];
  const [mainNudge, secondNudge] = oneColour
    ? [0, 0]
    : handleNudges(mainHue, secondHue);
  const nudges: Record<WheelHandle, number> = {
    main: mainNudge,
    second: secondNudge,
  };

  const hueAt = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return angleFromPoint(
      { x: box.left + box.width / 2, y: box.top + box.height / 2 },
      { x: event.clientX, y: event.clientY },
    );
  };

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    const pressed = (event.target as HTMLElement).closest<HTMLElement>(
      "[data-handle]",
    );
    const hue = hueAt(event);
    let handle = pressed?.dataset.handle as WheelHandle | undefined;
    if (!handle) {
      // A press on the ring takes the handle that is nearest, and moves it there.
      handle = handles.reduce((nearest, next) =>
        hueDistance(hues[next], hue) < hueDistance(hues[nearest], hue)
          ? next
          : nearest,
      );
      changes[handle]?.(hue);
      stage.current
        ?.querySelector<HTMLElement>(`[data-handle="${handle}"]`)
        ?.focus();
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    setDragging(handle);
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (dragging) changes[dragging]?.(hueAt(event));
  };

  const onKeyDown = (
    event: KeyboardEvent<HTMLDivElement>,
    handle: WheelHandle,
  ) => {
    const hue = hueAfterKey(hues[handle], event.key, event.shiftKey);
    if (hue === undefined) return;
    event.preventDefault();
    changes[handle]?.(hue);
  };

  return (
    // The ring is masked, so the handles and the middle sit in a box over it.
    <div
      ref={stage}
      className={cx(
        "relative size-[var(--cw)] flex-none touch-none",
        size ? sizes[size] : sizes.density,
        className,
      )}
      style={hueStyle(mainHue, secondHue)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={() => setDragging(null)}
      onPointerCancel={() => setDragging(null)}
    >
      <div aria-hidden className={ring} />
      {handles.map((handle) => (
        <div
          key={handle}
          data-handle={handle}
          role="slider"
          tabIndex={0}
          aria-label={handleNames[handle]}
          aria-valuemin={0}
          aria-valuemax={359}
          aria-valuenow={hues[handle]}
          className={cx(
            handleBase,
            place,
            handleLook[handle],
            focusedHandle === handle && "outline-accent!",
            (dragging === handle || draggedHandle === handle) && dragged,
          )}
          style={
            { "--a": `${hues[handle] + nudges[handle]}deg` } as CSSProperties
          }
          onKeyDown={(event) => onKeyDown(event, handle)}
          onFocus={() => onFocusedHandleChange?.(handle)}
          onBlur={() => onFocusedHandleChange?.(null)}
        >
          {handle === "main" ? "1" : "2"}
        </div>
      ))}
      <span
        aria-hidden
        className={cx(
          "absolute top-1/2 left-1/2 size-[calc(var(--cw)*.32)] -translate-x-1/2 -translate-y-1/2 rounded-full [box-shadow:inset_0_0_0_1px_var(--line)]",
          oneColour
            ? "bg-[var(--c1)]"
            : "[background:linear-gradient(135deg,var(--c1)_50%,var(--c2)_50%)]",
        )}
      />
    </div>
  );
}

// One colour as a well: the square with its number, and the name.
function Well({
  handle,
  same = false,
  focused = false,
}: {
  handle: WheelHandle;
  /** The second colour is the same as the main one: the square is empty, with a ring. */
  same?: boolean;
  /** Its handle has the focus: the well takes the focus border. */
  focused?: boolean;
}) {
  return (
    <div
      className={cx(
        "flex h-control min-w-[0] cursor-default items-center gap-2 rounded-sm border border-solid bg-control px-3 type-label",
        "transition-colors duration-fast ease-standard hover:bg-control-hover",
        focused
          ? "border-accent outline-solid outline-accent outline-focus outline-offset-focus"
          : "border-line",
        same ? "text-text-2" : "text-text",
      )}
    >
      <span
        aria-hidden
        className={cx(
          "grid size-icon flex-none place-items-center rounded-xs type-caption [font-weight:700] tracking-[0]",
          same
            ? "bg-transparent [box-shadow:inset_0_0_0_1px_var(--text-3)]"
            : "[box-shadow:inset_0_0_0_1px_var(--line)]",
          !same && handle === "main" && "bg-[var(--c1)] text-on-accent",
          !same && handle === "second" && "bg-[var(--c2)] text-[#14161A]",
        )}
      >
        {same ? null : handle === "main" ? "1" : "2"}
      </span>
      <span className="min-w-[0] flex-1 truncate">
        {same ? "Same as main colour" : handleNames[handle]}
      </span>
    </div>
  );
}

export type ColourWheelProps = ColourRingProps & {
  /**
   * The One colour only switch shows when this is given. A person who sets
   * an accent of their own has two colours; a switch lets them reduce it to one.
   */
  onOneColourChange?: (oneColour: boolean) => void;
  /** The line under the wells: "Drag a handle round the ring, or use the arrow keys." */
  hint?: boolean;
  /**
   * The line that says whether text stays readable in the two colours:
   * `true` "Checked: text stays readable", `false` a warning the person may
   * keep. Left out, no line.
   */
  readable?: boolean;
  /** A line over the wells, such as a field label. */
  children?: ReactNode;
};

/**
 * Makes an accent of one's own: one ring of hues with two handles, and the
 * two colours as wells with their names. The ring is beside the wells from
 * 420 wide, and over them when narrower. The wheel sets the hue only.
 */
export function ColourWheel({
  mainHue,
  secondHue,
  oneColour = false,
  focusedHandle,
  onFocusedHandleChange,
  onOneColourChange,
  hint = false,
  readable,
  className,
  children,
  ...ringProps
}: ColourWheelProps) {
  // A real focus takes the well's border too.
  const [focus, setFocus] = useState<WheelHandle | null>(null);
  const focused = focusedHandle ?? focus;
  return (
    // The wheel is the query container: the wells go beside the ring from 420 wide.
    <div
      className={cx(
        "@container flex w-full min-w-[0] flex-col items-center gap-4",
        className,
      )}
      style={hueStyle(mainHue, secondHue)}
    >
      {children}
      <div className="flex w-full min-w-[0] flex-col items-center gap-4 @min-[420px]:flex-row @min-[420px]:gap-6">
        <ColourRing
          mainHue={mainHue}
          secondHue={secondHue}
          oneColour={oneColour}
          focusedHandle={focusedHandle}
          onFocusedHandleChange={(handle) => {
            setFocus(handle);
            onFocusedHandleChange?.(handle);
          }}
          {...ringProps}
        />
        <div className="flex w-full min-w-[0] flex-col gap-3 @min-[420px]:max-w-[280px] @min-[420px]:flex-1">
          <div className="grid w-full grid-cols-2 gap-2 @min-[420px]:grid-cols-1 @max-[359px]:grid-cols-1">
            <Well handle="main" focused={focused === "main"} />
            <Well
              handle="second"
              same={oneColour}
              focused={focused === "second"}
            />
          </div>
          {onOneColourChange ? (
            <Setting title="One colour only" className="px-[0]!">
              <Toggle
                aria-label="One colour only"
                checked={oneColour}
                onCheckedChange={onOneColourChange}
              />
            </Setting>
          ) : null}
          {hint ? (
            <span className="type-label text-text-2">
              Drag a handle round the ring, or use the arrow keys.
            </span>
          ) : null}
        </div>
      </div>
      {readable === true ? (
        <NoteOk className="self-start">Checked: text stays readable</NoteOk>
      ) : null}
      {readable === false ? (
        // A warning only: the colours can be kept. The word and the mark carry it.
        <p
          role="status"
          className="m-[0] flex items-start gap-2 self-start type-label text-text [font-weight:600]!"
        >
          <Warning className="mt-[1px] size-icon-sm flex-none text-warning" />
          <span>
            Text may be hard to read in these colours. You can keep them.
          </span>
        </p>
      ) : null}
    </div>
  );
}
