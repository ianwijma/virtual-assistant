// Temporary decision previews. ?pane=<name> shows one panel, ?board=<n> one picture.
import {
  CaretDown,
  CaretRight,
  Desktop,
  DeviceMobile,
  HeemIconProvider,
  SlidersHorizontal,
} from "@heem/assets/icons";
import type { ListedDevice } from "@heem/bridge";
import {
  Backdrop,
  Banner,
  Button,
  Chip,
  Dot,
  Field,
  Glass,
  Icon,
  IconBox,
  Label,
  List,
  Loader,
  PageHead,
  ReducedMotionProvider,
  Row,
  SettingsGrid,
  SettingsGroup,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import "./styles.css";
import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import {
  kindIcon,
  kindLabel,
} from "../../../apps/web-admin/src/pages/devices/DevicesList";
import { SetupPane } from "../src/setup/Pane";
import { RoomField } from "../src/setup/RoomField";
import { WaitingPane } from "../src/setup/WaitingPane";

const nothing = () => {};
const rooms = ["Living room", "Kitchen", "Bedroom"];

// ---- Picture 1: the admin panel's list ----

type Sample = Pick<ListedDevice, "name" | "kind" | "form" | "connected">;

const devices: Sample[] = [
  { name: "iPhone", kind: "personal", form: "web_app", connected: true },
  { name: "MacBook", kind: "personal", form: "desktop", connected: false },
  { name: "Kitchen tablet", kind: "household", form: "tablet", connected: true },
];
const browsers: Sample[] = [
  { name: "Safari", kind: "personal", form: "admin_panel", connected: true },
  { name: "Chrome", kind: "personal", form: "admin_panel", connected: false },
  { name: "Safari", kind: "personal", form: "admin_panel", connected: false },
];

const deviceRows = (list: Sample[]) =>
  list.map((one, place) => {
    const state = one.connected ? "Online" : "Offline";
    return (
      <Row
        // biome-ignore lint/suspicious/noArrayIndexKey: fixed sample list
        key={place}
        leading={
          <IconBox>
            <Icon icon={kindIcon(one.kind, one.form)} small />
          </IconBox>
        }
        title={one.name}
        description={`${state} · ${kindLabel(one.kind, one.form)}`}
        end={
          <Dot kind={one.connected ? "success" : "neutral"} label={state} />
        }
        onClick={nothing}
      />
    );
  });

function AdminSurface({ children }: { children: ReactNode }) {
  return (
    <div className="compact bg-bg text-text">
      <Backdrop className="p-3">
        <Glass className="flex flex-col gap-2 p-2">{children}</Glass>
      </Backdrop>
    </div>
  );
}

function AdminList({ signIns }: { signIns: "folded" | "open" | "hidden" }) {
  return (
    <AdminSurface>
      <div className="flex flex-col">
        <Label>Devices</Label>
        <List>{deviceRows(devices)}</List>
      </div>
      {signIns === "hidden" ? null : (
        <div className="flex flex-col">
          <List>
            <Row
              leading={
                <IconBox>
                  <Icon icon={SlidersHorizontal} small />
                </IconBox>
              }
              title="Admin panel sign-ins"
              end={
                <span className="flex items-center gap-2 text-text-2">
                  <Chip>3</Chip>
                  <Icon icon={signIns === "open" ? CaretDown : CaretRight} small />
                </span>
              }
              onClick={nothing}
            />
            {signIns === "open" ? deviceRows(browsers) : null}
          </List>
        </div>
      )}
    </AdminSurface>
  );
}

// ---- The setup pane "Name this device" ----

function NamePane({
  name,
  room = "",
  children,
  under,
}: {
  name: string;
  room?: string;
  /** The open device dropdown. */
  children?: ReactNode;
  under?: ReactNode;
}) {
  return (
    <SetupPane
      step={2}
      steps={3}
      symbol={Desktop}
      title="Name this device"
      lead="Its name and room tell your devices apart."
      onBack={nothing}
      onContinue={nothing}
    >
      <div className="relative">
        <Field
          label="Device name"
          value={name}
          onValueChange={nothing}
          autoFocus={Boolean(children)}
          autoComplete="off"
        />
        {children}
      </div>
      {under}
      <RoomField rooms={rooms} value={room} onValueChange={nothing} />
    </SetupPane>
  );
}

// The look of RoomField's list, for devices.
function Dropdown({ children }: { children: ReactNode }) {
  return (
    <div
      role="listbox"
      aria-label="Devices"
      className="absolute top-full w-full z-10 mt-1 flex flex-col rounded-md border border-solid border-glass-edge bg-glass-solid p-1 shadow-[var(--shadow-3)]"
    >
      {children}
    </div>
  );
}

function Option({
  second,
  icon,
  end,
  off,
  title = "iPhone",
}: {
  title?: string;
  second?: string;
  icon?: boolean;
  end?: ReactNode;
  off?: boolean;
}) {
  return (
    <div
      role="option"
      tabIndex={-1}
      aria-selected={false}
      aria-disabled={off}
      className="type-body flex items-center gap-3 rounded-sm px-3 py-2 text-text"
    >
      <span className={`flex min-w-[0] flex-1 items-center gap-3 ${off ? "opacity-40" : ""}`}>
        {icon ? (
          <span className="flex text-text-2">
            <Icon icon={DeviceMobile} small />
          </span>
        ) : null}
        <span className="flex min-w-[0] flex-col">
          <span>{title}</span>
          {second ? <span className="type-label text-text-2">{second}</span> : null}
        </span>
      </span>
      {end}
    </div>
  );
}

// ---- Picture 3: waiting ----

function NumberPane() {
  return (
    <SetupPane
      step={2}
      steps={3}
      symbol={Desktop}
      title="Waiting for approval"
      lead="An admin of the household approves this device."
    >
      <p className="type-display-xl m-[0] text-center">47</p>
      <p className="type-body m-[0] text-center text-text-2">
        Check that the admin sees the same number
      </p>
      <div className="flex items-center justify-center text-text-2">
        <Loader />
      </div>
    </SetupPane>
  );
}

function AdminWaiting({ title, line }: { title: string; line: string }) {
  const asked = line.startsWith("Asked");
  return (
    <AdminSurface>
      <div className="flex flex-col">
        <Label>Waiting for approval</Label>
        <List>
          <Row
            leading={
              <IconBox>
                <Icon icon={kindIcon("household", "tablet")} small />
              </IconBox>
            }
            title={title}
            description={line}
            end={<Dot kind="warning" label="Waiting" />}
            selected
            onClick={nothing}
          />
        </List>
      </div>
      <div className="mt-2 flex flex-col gap-3 border-0 border-t border-solid border-line p-2 pt-4">
        <PageHead
          path={["Devices", title]}
          title={title}
          leading={
            <IconBox large>
              <Icon icon={kindIcon("household", "tablet")} />
            </IconBox>
          }
          status={
            <Chip kind="warning" dot>
              Waiting
            </Chip>
          }
        />
        <SettingsGroup heading="This device">
          <SettingsGrid>
            <Field label="Kind" readOnly value={kindLabel("household", "tablet")} />
            {asked ? <Field label="Asked at" readOnly value="14:32" /> : null}
            <Field label="Status" readOnly value="Waiting for approval" />
          </SettingsGrid>
        </SettingsGroup>
        <div className="flex gap-2">
          <Button kind="primary">Approve</Button>
          <Button>Reject</Button>
        </div>
      </div>
    </AdminSurface>
  );
}

// ---- The panels ----

const online = <Dot kind="success" label="Online" />;
const offline = <Dot kind="neutral" label="Offline" />;

const panes: Record<string, () => ReactNode> = {
  q1a: () => <AdminList signIns="folded" />,
  q1b: () => <AdminList signIns="open" />,
  q1c: () => <AdminList signIns="hidden" />,
  q2a: () => (
    <NamePane name="iPh">
      <Dropdown>
        <Option second="Living room" />
        <Option second="Bedroom" />
      </Dropdown>
    </NamePane>
  ),
  q2b: () => (
    <NamePane name="iPh">
      <Dropdown>
        <Option icon second="Living room · added 12 Dec" end={online} />
        <Option icon second="Bedroom · added 3 Nov" end={offline} />
      </Dropdown>
    </NamePane>
  ),
  q2c: () => (
    <NamePane name="iPh">
      <Dropdown>
        <Option />
        <Option />
      </Dropdown>
    </NamePane>
  ),
  "q3a-device": () => <NumberPane />,
  "q3a-admin": () => (
    <AdminWaiting title="Household tablet · 47" line="Waiting · Household tablet" />
  ),
  "q3b-device": () => <WaitingPane step={2} steps={3} />,
  "q3b-admin": () => (
    <AdminWaiting title="Household tablet" line="Asked at 14:32" />
  ),
  q4a: () => (
    <>
      <NamePane name="iPhone" room="Living room" />
      <div className="fixed inset-[0px] z-[10]">
        <SheetLayer onDismiss={nothing}>
          <Sheet
            title="Use iPhone here?"
            actions={
              <>
                <Button>Cancel</Button>
                <Button kind="primary">Use it here</Button>
              </>
            }
          >
            <p className="type-body m-[0] text-text-2">
              iPhone is online now. It is signed out there, and this device takes
              its place.
            </p>
          </Sheet>
        </SheetLayer>
      </div>
    </>
  ),
  q4b: () => (
    <NamePane
      name="iPhone"
      room="Living room"
      under={
        <Banner kind="warning">
          iPhone is online now. It is signed out there when you continue.
        </Banner>
      }
    />
  ),
  q4c: () => (
    <NamePane name="iPh">
      <Dropdown>
        <Option icon off second="Living room" end={<Chip>In use</Chip>} />
        <Option icon second="Bedroom" end={offline} />
      </Dropdown>
    </NamePane>
  ),
};

// ---- The boards: the panel screenshots side by side ----

type Board = { question: string; options: { name: string; parts: string[] }[] };

const boards: Record<string, Board> = {
  1: {
    question: "Where do admin panel sign-ins show?",
    options: [
      { name: "A · Own list, folded", parts: ["q1a"] },
      { name: "B · Own list, open", parts: ["q1b"] },
      { name: "C · Not shown", parts: ["q1c"] },
    ],
  },
  2: {
    question: "What does each device in the dropdown show?",
    options: [
      { name: "A · Name and room", parts: ["q2a"] },
      { name: "B · Name, room and date", parts: ["q2b"] },
      { name: "C · Name only", parts: ["q2c"] },
    ],
  },
  3: {
    question: "How does an admin know which device is asking?",
    options: [
      { name: "A · Number on both", parts: ["q3a-device", "q3a-admin"] },
      { name: "B · Kind and time", parts: ["q3b-device", "q3b-admin"] },
    ],
  },
  4: {
    question: "You choose a device that is online now. What happens?",
    options: [
      { name: "A · Ask first", parts: ["q4a"] },
      { name: "B · Warn in the pane", parts: ["q4b"] },
      { name: "C · Cannot choose it", parts: ["q4c"] },
    ],
  },
};

function BoardView({ number }: { number: string }) {
  const board = boards[number];
  if (!board) return null;
  return (
    <div className="flex w-max flex-col gap-5 bg-bg p-5 text-text">
      <header className="flex flex-col gap-1">
        <h1 className="type-title m-[0]">Question {number} of 9</h1>
        <p className="type-body m-[0] text-text-2">{board.question}</p>
      </header>
      <div className="flex items-start gap-5">
        {board.options.map((option) => (
          <figure key={option.name} className="m-[0] flex w-[390px] flex-col gap-3">
            <figcaption className="type-heading">{option.name}</figcaption>
            {option.parts.map((part, place) => (
              <div key={part} className="flex flex-col gap-2">
                {option.parts.length > 1 ? (
                  <span className="type-label text-text-2">
                    {place === 0 ? "The new device" : "The admin panel"}
                  </span>
                ) : null}
                <img
                  alt={part}
                  src={`/${part}.png`}
                  width={390}
                  className="block rounded-lg border border-solid border-line"
                />
              </div>
            ))}
          </figure>
        ))}
      </div>
    </div>
  );
}

const query = new URLSearchParams(window.location.search);
const board = query.get("board");
const pane = panes[query.get("pane") ?? ""];
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        {board ? (
          <BoardView number={board} />
        ) : (
          <div className="bg-bg text-text">{pane?.()}</div>
        )}
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}
