import {
  Browser,
  Desktop,
  DeviceMobile,
  DeviceTablet,
  Plus,
  SlidersHorizontal,
} from "@heem/assets/icons";
import type { DeviceForm, ExistingDevice } from "@heem/bridge";
import { Dot, Field, Icon } from "@heem/ui";
import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { type DeviceChoice, deviceLine, matchDevices } from "./existingDevices";

const FORM_ICONS: Record<DeviceForm, typeof Desktop> = {
  phone: DeviceMobile,
  tablet: DeviceTablet,
  desktop: Desktop,
  web_app: Browser,
  admin_panel: SlidersHorizontal,
};

/** The key of the line "Create new device". The others have their device's id. */
const NEW_DEVICE = "create-new-device";

/** The list is at most this tall, and never lower than about three lines. */
const MOST_HEIGHT = 320;
const LEAST_HEIGHT = 176;
/** Between the list and the edge of what is in view. */
const EDGE = 12;

/**
 * The height that the list may have under the field: up to the bottom of what
 * is in view, which a phone's keyboard makes smaller. When that is too little,
 * the field is scrolled to the top first.
 */
function useListHeight(isOpen: boolean) {
  const field = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(MOST_HEIGHT);
  useLayoutEffect(() => {
    if (!isOpen) return;
    const view = window.visualViewport;
    const roomBelow = () => {
      const bottom = field.current?.getBoundingClientRect().bottom ?? 0;
      const end = view ? view.offsetTop + view.height : window.innerHeight;
      return end - bottom - EDGE;
    };
    const fit = () =>
      setHeight(Math.min(MOST_HEIGHT, Math.max(LEAST_HEIGHT, roomBelow())));
    const fitInView = () => {
      if (roomBelow() < LEAST_HEIGHT)
        field.current?.scrollIntoView?.({ block: "start" });
      fit();
    };
    fitInView();
    view?.addEventListener("resize", fitInView);
    view?.addEventListener("scroll", fit);
    window.addEventListener("scroll", fit, true);
    return () => {
      view?.removeEventListener("resize", fitInView);
      view?.removeEventListener("scroll", fit);
      window.removeEventListener("scroll", fit, true);
    };
  }, [isOpen]);
  return { field, height };
}

/**
 * The name of this device, which searches the existing devices. The person
 * always chooses a line: one of those, or "Create new device" with the typed
 * name. Arrow keys move, Enter takes the lit line, Escape closes the list.
 */
export function DeviceNameField(props: {
  /** Empty until they arrive, or when they cannot be had. */
  devices: ExistingDevice[];
  value: string;
  /** Typing. It takes the choice back. */
  onValueChange: (name: string) => void;
  choice: DeviceChoice | undefined;
  onChoose: (choice: DeviceChoice) => void;
  /** It can be read, not changed: the device is being registered. */
  readOnly?: boolean;
}) {
  const { devices, value, onValueChange, choice, onChoose } = props;
  const { readOnly = false } = props;
  const listId = useId();
  const [isOpened, setOpen] = useState(false);
  const open = isOpened && !readOnly;
  // By its key, not its place: a list that arrives late moves the lines.
  const [lit, setLit] = useState<string>();
  const list = useRef<HTMLDivElement>(null);
  const { field, height } = useListHeight(open);
  const found = matchDevices(devices, value);
  const canCreate = value.trim() !== "";
  // The lines that can be taken, in order.
  const keys = [
    ...found.map(({ device }) => device),
    ...(canCreate ? [NEW_DEVICE] : []),
  ];
  const idOf = (key: string) => `${listId}-${key}`;
  // The lit line can leave the list: then none is lit.
  const litPlace = open && lit !== undefined ? keys.indexOf(lit) : -1;
  const litKey = keys[litPlace];

  // The devices fade out at the bottom while there are more below.
  const scroller = useRef<HTMLDivElement>(null);
  const [hasMore, setHasMore] = useState(false);
  const look = () => {
    const shown = scroller.current;
    setHasMore(
      !!shown && shown.scrollHeight - shown.scrollTop - shown.clientHeight > 1,
    );
  };
  // After each draw: the devices, the text and the height all change it.
  useLayoutEffect(look);

  // The arrow keys keep the lit line in view.
  const isByKey = useRef(false);
  useEffect(() => {
    if (!isByKey.current || litPlace < 0) return;
    isByKey.current = false;
    list.current
      ?.querySelectorAll('[role="option"]')
      [litPlace]?.scrollIntoView?.({ block: "nearest" });
  }, [litPlace]);

  const close = () => {
    setOpen(false);
    setLit(undefined);
  };
  const take = (key: string) => {
    if (!keys.includes(key)) return;
    const device = found.find((one) => one.device === key);
    close();
    onChoose(device ? { kind: "existing", device } : { kind: "new" });
  };

  const onKeyDown = (
    event: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>,
  ) => {
    if (readOnly) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) {
        setOpen(true);
        return;
      }
      isByKey.current = true;
      const place =
        event.key === "ArrowDown"
          ? Math.min(litPlace + 1, keys.length - 1)
          : Math.max(litPlace - 1, 0);
      setLit(keys[place]);
    } else if (
      event.key === "Enter" &&
      !event.nativeEvent.isComposing &&
      litKey !== undefined
    ) {
      event.preventDefault();
      take(litKey);
    } else if (event.key === "Escape" && open) {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  };

  const line = (key: string) => ({
    id: idOf(key),
    isLit: key === litKey,
    onLight: () => setLit(key),
    onTake: () => take(key),
  });

  return (
    <div ref={field} className="relative scroll-mt-4">
      <Field
        label="Device name"
        value={value}
        autoComplete="off"
        role="combobox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-autocomplete="list"
        aria-activedescendant={litKey === undefined ? undefined : idOf(litKey)}
        readOnly={readOnly}
        onValueChange={(name) => {
          onValueChange(name);
          setOpen(true);
          setLit(undefined);
        }}
        // Once a line is chosen, only a touch opens the list again: the focus
        // also comes back here from the question about a device that is online.
        onFocus={() => {
          if (!choice && !readOnly) setOpen(true);
        }}
        onClick={() => {
          if (!readOnly) setOpen(true);
        }}
        onBlur={close}
        onKeyDown={onKeyDown}
      />
      {open && (
        <div
          ref={list}
          id={listId}
          role="listbox"
          aria-label="Devices"
          tabIndex={-1}
          // The field keeps the focus, also when the list is scrolled.
          onMouseDown={(event) => event.preventDefault()}
          onMouseLeave={() => setLit(undefined)}
          style={{ maxHeight: height }}
          className="absolute top-full z-10 mt-1 box-border flex w-full flex-col rounded-md border border-solid border-glass-edge bg-glass-solid p-1 shadow-[var(--shadow-3)]"
        >
          {found.length > 0 ? (
            <div
              ref={scroller}
              role="presentation"
              onScroll={look}
              className={`flex min-h-[0] flex-col overflow-y-auto overscroll-contain ${
                hasMore
                  ? "[mask-image:linear-gradient(to_top,transparent,black_var(--s-8))]"
                  : ""
              }`}
            >
              {found.map((device) => (
                <Line
                  key={device.device}
                  {...line(device.device)}
                  icon={FORM_ICONS[device.form ?? "desktop"]}
                  title={device.device_name}
                  second={deviceLine(device)}
                  end={
                    <Dot
                      kind={device.connected ? "success" : "neutral"}
                      label={device.connected ? "Online" : "Offline"}
                    />
                  }
                />
              ))}
            </div>
          ) : null}
          {/* Outside what scrolls: it is always in view. */}
          <Line
            {...line(NEW_DEVICE)}
            icon={Plus}
            title="Create new device"
            second={value.trim() || undefined}
            isOff={!canCreate}
          />
        </div>
      )}
    </div>
  );
}

function Line(props: {
  id: string;
  icon: typeof Desktop;
  title: string;
  second?: string;
  end?: ReactNode;
  isLit: boolean;
  isOff?: boolean;
  onLight: () => void;
  onTake: () => void;
}) {
  const { isOff = false } = props;
  return (
    // The field takes the keys for it.
    // biome-ignore lint/a11y/useKeyWithClickEvents: the field has the focus
    <div
      id={props.id}
      role="option"
      tabIndex={-1}
      aria-selected={props.isLit}
      aria-disabled={isOff || undefined}
      onClick={props.onTake}
      onMouseMove={isOff ? undefined : props.onLight}
      className={`type-body flex flex-none items-center gap-3 rounded-sm px-3 py-2 text-text ${
        isOff ? "opacity-40" : "cursor-pointer"
      } ${props.isLit ? "bg-accent-soft" : ""}`}
    >
      <span className="flex text-text-2">
        <Icon icon={props.icon} small />
      </span>
      <span className="flex min-w-[0] flex-1 flex-col">
        <span className="truncate">{props.title}</span>
        {props.second ? (
          <span className="type-label truncate text-text-2">
            {props.second}
          </span>
        ) : null}
      </span>
      {props.end}
    </div>
  );
}
