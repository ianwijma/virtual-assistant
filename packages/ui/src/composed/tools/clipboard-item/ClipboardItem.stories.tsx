import {
  CaretLeft,
  ChatCircle,
  ClockCounterClockwise,
  Desktop,
  DeviceMobile,
  House,
  MagnifyingGlass,
  Sparkle,
  SquaresFour,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Button } from "../../../core/button/Button";
import { Field } from "../../../core/field/Field";
import { Hint, Hints } from "../../../core/key/Key";
import { EmptyLine } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import {
  Cell,
  Cells,
  OnBackdrop,
  OnGlass,
  OnPlain,
} from "../../../core/story/stories";
import { Glass, Scrim, Surface } from "../../../core/surface/Surface";
import {
  type ClipboardFact,
  ClipboardPreview,
  type ClipboardPreviewProps,
  ClipboardRow,
  ClipboardRowList,
  type ClipboardRowProps,
  ClipboardSheet,
  type ClipboardSheetProps,
  ClipboardSource,
} from "./ClipboardItem";

const meta: Meta<typeof ClipboardRow> = {
  title: "Tools/Clipboard Item",
  component: ClipboardRow,
};
export default meta;
type Story = StoryObj<typeof ClipboardRow>;

// ---- Stand-ins. The sheet's frame, the phone's top bar and tab bar and the
// launcher's window are other components; simple boxes here.

// The slice of a phone screen, with the top bar over the top and the tab bar over the foot.
function Phone({
  width,
  height,
  children,
  sheet,
}: {
  width: number;
  height: number;
  children: ReactNode;
  sheet?: ReactNode;
}) {
  const tabs = [
    { name: "Overview", icon: <House /> },
    { name: "Juno", icon: <Sparkle /> },
    { name: "Timeline", icon: <ClockCounterClockwise /> },
    { name: "Chat", icon: <ChatCircle /> },
  ];
  return (
    <div
      className="relative max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid bg-bg"
      style={{ width, height }}
    >
      <div className="flex flex-col gap-2 px-3 pt-[calc(var(--s-3)+var(--control-h-sm)+var(--s-4)+2px+var(--s-2))] pb-[74px]">
        {children}
      </div>
      <Glass className="absolute inset-x-3 top-3 flex items-center gap-2 px-3 py-2">
        <span className="type-label flex flex-1 items-center gap-1 text-text-2">
          <CaretLeft />
          All
        </span>
        <span className="type-body-strong">Clipboard</span>
        <span className="flex-1" />
      </Glass>
      <Glass
        thick
        className="absolute inset-x-2 bottom-3 z-[3] flex items-stretch rounded-xl p-1"
      >
        {tabs.map((tab) => (
          <span
            key={tab.name}
            className="type-caption flex flex-1 flex-col items-center gap-1 px-1 py-2 text-text-2 tracking-[0]!"
          >
            {tab.icon}
            {tab.name}
          </span>
        ))}
        <span className="my-2 mx-1 w-px flex-none bg-line" />
        <span className="type-caption flex flex-1 flex-col items-center gap-1 px-1 py-2 text-accent-text [font-weight:600] tracking-[0]!">
          <SquaresFour />
          All
        </span>
      </Glass>
      {sheet}
    </div>
  );
}

// The core sheet: the page dimmed behind it, a thick glass card over it.
function SheetFrame({
  children,
  fallback,
}: {
  children: ReactNode;
  fallback?: "no-blur";
}) {
  return (
    <div className="absolute inset-[0px] z-[5] flex items-center justify-center p-3">
      <Scrim className="absolute inset-[0px] backdrop-blur-[3px]" />
      <Glass
        thick
        fallback={fallback}
        className="relative flex max-h-full w-[min(100%,384px)] flex-col gap-3 rounded-xl p-4"
      >
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label="Close"
          icon={<X />}
          className="absolute! top-2 right-2 z-[1]"
        />
        {children}
      </Glass>
    </div>
  );
}

// The launcher's window: glass, the search line, the body and the hints.
function Window({
  width,
  height,
  fallback,
  search = "Search what you copied",
  children,
  withHints = true,
}: {
  width: number;
  height: number;
  fallback?: "no-blur";
  search?: string;
  children: ReactNode;
  withHints?: boolean;
}) {
  return (
    <Glass
      fallback={fallback}
      className="relative flex max-w-full flex-none flex-col gap-2 rounded-xl p-2"
      style={{ width, height }}
    >
      <Field
        aria-label={search}
        placeholder={search}
        icon={<MagnifyingGlass />}
      />
      {children}
      {withHints ? (
        <Hints className="py-[0px]!">
          <Hint end keys="↵">
            Copy
          </Hint>
          <Hint keys={["Ctrl", "K"]}>Actions</Hint>
        </Hints>
      ) : null}
    </Glass>
  );
}

// A plain surface with the list in it, as the phone shows it.
function PlainList({ children }: { children: ReactNode }) {
  return (
    <Surface className="w-full min-w-[0]">
      <ClipboardRowList>{children}</ClipboardRowList>
    </Surface>
  );
}

// The pane's width on the page.
function Pane({ children }: { children: ReactNode }) {
  return <div className="w-[380px] max-w-full">{children}</div>;
}

// Stand-in for the page's quiet sentence in the middle of an empty list.
function Quiet({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-1 items-center justify-center p-6 text-center">
      <EmptyLine className="max-w-[34ch] p-[0]!">{children}</EmptyLine>
    </div>
  );
}

// ---- The words of the page.

const parcel: ClipboardRowProps = {
  kind: "text",
  title: "Pick up the parcel from next door",
  device: "Sam’s phone",
  when: "14 min ago",
};
const dinner: ClipboardRowProps = {
  kind: "text",
  title:
    "Dinner on Saturday: starters, a pasta main, then fruit and cheese, and ask Jo about the wine",
  device: "This phone",
  when: "3 h ago",
};
const recipe: ClipboardRowProps = {
  kind: "link",
  title: "recipes.example/pasta",
  device: "Alex’s desktop",
  when: "2 min ago",
};
const tabletImage: ClipboardRowProps = {
  kind: "image",
  title: "Image, 1200 × 800",
  device: "Kitchen tablet",
  when: "1 h ago",
};
const squareImage: ClipboardRowProps = {
  kind: "image",
  title: "Image, 800 × 800",
  thumbnail: "b",
  device: "This phone",
  when: "Yesterday",
};
const gitSwitch: ClipboardRowProps = {
  kind: "code",
  title: "git switch -c fix/timer-sound",
  device: "Alex’s desktop",
  when: "Yesterday",
};
const secret: ClipboardRowProps = {
  kind: "hidden",
  title: "Hidden",
  device: "Alex’s desktop",
  when: "2 h ago",
};

const rows = (list: ClipboardRowProps[]) =>
  list.map((row) => <ClipboardRow key={row.title + row.when} {...row} />);

// The launcher's one-line rows.
const launcherRows: ClipboardRowProps[] = [
  {
    kind: "text",
    title: "Pasta, 8 minutes",
    device: "Sam’s phone",
    when: "now",
    inline: true,
  },
  {
    kind: "link",
    title: "recipes.example/pasta",
    device: "Alex’s desktop",
    when: "4 m",
    inline: true,
  },
  {
    kind: "image",
    title: "Image, 1200 × 800",
    device: "Kitchen tablet",
    when: "1 h",
    inline: true,
  },
  {
    kind: "code",
    title: "git switch -c fix/timer-sound",
    when: "Mon",
    pinned: true,
    inline: true,
  },
  {
    kind: "hidden",
    title: "Hidden",
    device: "Alex’s desktop",
    when: "2 h",
    inline: true,
  },
];

// The list with one row highlighted and, maybe, one that says Copied.
function LauncherList({
  selected,
  copied,
  className,
}: {
  selected: number;
  copied?: number;
  className?: string;
}) {
  return (
    <ClipboardRowList inset className={className}>
      {launcherRows.map((row, place) => (
        <ClipboardRow
          key={row.title}
          {...row}
          selected={place === selected}
          copied={place === copied}
        />
      ))}
    </ClipboardRowList>
  );
}

const fact = (term: string, detail: ReactNode): ClipboardFact => ({
  term,
  detail,
});

const pastaText = "Pasta, 8 minutes. Salt the water first.";
const pastaFacts = [
  fact("Copied on", "Sam’s phone"),
  fact("When", "Today, 09:41"),
  fact("Size", "41 characters"),
];
const pasta: ClipboardPreviewProps = {
  entryId: "entry-pasta",
  kind: "text",
  label: "Text",
  text: pastaText,
  facts: pastaFacts,
};
const longText = [
  "Dinner on Saturday",
  "Starters: bruschetta, olives",
  "Main: pasta with the tomato sauce, 8 minutes",
  "Then fruit and cheese",
  "Ask Jo about the wine",
  "Ask Sam about the oat milk",
  "Bring the big table from the shed",
  "Candles, the long ones",
  "Plates for ten",
  "Music: the quiet playlist",
  "Start the sauce at five",
  "Salt the water first",
  "Tell the neighbours",
  "Clean the hall",
].join("\n");
const longPreview: ClipboardPreviewProps = {
  entryId: "entry-dinner",
  kind: "text",
  label: "Text",
  text: longText,
  facts: [
    fact("Copied on", "This computer"),
    fact("When", "Today, 06:12"),
    fact("Size", "312 characters, 14 lines"),
  ],
  note: "The whole text. It scrolls inside past eight lines.",
};
const linkPreview: ClipboardPreviewProps = {
  entryId: "entry-recipe-link",
  kind: "link",
  label: "Link",
  text: "https://recipes.example/pasta/quick-tomato",
  facts: [
    fact("Site", "recipes.example"),
    fact("Copied on", "Alex’s desktop"),
    fact("When", "Today, 09:39"),
  ],
  note: "Ctrl O opens it in the browser.",
};
const imagePreview: ClipboardPreviewProps = {
  entryId: "entry-tablet-image",
  kind: "image",
  label: "Image",
  facts: [
    fact("Size", "1200 × 800, 340 KB"),
    fact("Copied on", "Kitchen tablet"),
    fact("When", "Today, 08:40"),
  ],
};
const codePreview: ClipboardPreviewProps = {
  entryId: "entry-git-switch",
  kind: "code",
  label: "Text, as code",
  text: "git switch -c fix/timer-sound\ngit push -u origin fix/timer-sound",
  facts: [
    fact("Copied on", "Alex’s desktop"),
    fact("When", "Yesterday, 17:20"),
    fact("Size", "2 lines"),
  ],
};
const hiddenFacts = [
  fact("Copied on", "Alex’s desktop"),
  fact("When", "Today, 07:55"),
  fact("Kept", "On this computer only"),
];

// ---- The sheets of the page.

const linkSheet: ClipboardSheetProps = {
  entryId: "entry-recipe-link",
  kind: "link",
  label: "Link",
  device: "Alex’s desktop",
  when: "2 min ago",
  text: "https://recipes.example/pasta/quick-tomato",
  facts: "Text · 41 characters",
  copyable: true,
};
const textSheet: ClipboardSheetProps = {
  entryId: "entry-parcel",
  kind: "text",
  label: "Text",
  device: "Sam’s phone",
  when: "14 min ago",
  text: "Pick up the parcel from next door. Ask for Mia, the blue door.",
  facts: "Text · 59 characters",
  copyable: true,
};
const imageSheet: ClipboardSheetProps = {
  entryId: "entry-tablet-image",
  kind: "image",
  label: "Image",
  device: "Kitchen tablet",
  when: "1 h ago",
  facts: "Image · 1200 × 800, 340 KB",
};

// The list that stays behind a sheet.
function ListBehind() {
  return (
    <PlainList>
      {rows([
        parcel,
        recipe,
        tabletImage,
        {
          kind: "text",
          title: "Dinner on Saturday",
          device: "This phone",
          when: "3 h ago",
        },
      ])}
    </PlainList>
  );
}

function SheetOnPhone({
  caption,
  fallback,
  ...sheet
}: ClipboardSheetProps & { caption: string; fallback?: "no-blur" }) {
  return (
    <Cell caption={caption}>
      <Phone
        width={360}
        height={560}
        sheet={
          <SheetFrame fallback={fallback}>
            <ClipboardSheet {...sheet} />
          </SheetFrame>
        }
      >
        <ListBehind />
      </Phone>
    </Cell>
  );
}

// ---- Stories, one for each section of the page.

export const TheRowByKind: Story = {
  name: "The row, by kind",
  render: () => (
    <OnBackdrop align="top">
      <Cell
        caption="Roomy: text, long text, link, two images, code, a hidden item"
        width={360}
      >
        <PlainList>
          {rows([
            parcel,
            dinner,
            recipe,
            tabletImage,
            squareImage,
            gitSwitch,
            secret,
          ])}
        </PlainList>
      </Cell>
    </OnBackdrop>
  ),
};

const rowStates: { caption: string; row: Partial<ClipboardRowProps> }[] = [
  { caption: "At rest", row: {} },
  { caption: "Pointed at", row: { state: "hover" } },
  { caption: "Pressed", row: { state: "active" } },
  { caption: "Focus by key", row: { state: "focus" } },
  { caption: "Highlighted", row: { selected: true } },
  { caption: "Copied, for a moment", row: { selected: true, copied: true } },
  { caption: "Pinned", row: { pinned: true } },
  {
    caption: "Waiting to send: the second line says it",
    row: { waiting: true },
  },
  {
    caption: "From another device: its icon before its name",
    row: { deviceIcon: DeviceMobile },
  },
  { caption: "From this device: no icon", row: { device: "This phone" } },
];

// Pointed at, pressed and focus are stills of the pointer and key states.
export const TheRowInEachState: Story = {
  name: "The row, in each state",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      // The ring belongs to the row's own button.
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      {rowStates.map((cell) => (
        <Cell key={cell.caption} caption={cell.caption}>
          <PlainList>
            <ClipboardRow {...parcel} {...cell.row} />
          </PlainList>
        </Cell>
      ))}
    </OnBackdrop>
  ),
};

export const TheRowInTheLauncher: Story = {
  name: "The row in the launcher",
  render: () => (
    <OnGlass>
      <Cells align="top">
        <Cell caption="Compact: kinds, a pin, a hidden item">
          <LauncherList selected={0} className="w-[340px]" />
        </Cell>
        <Cell caption="Compact: copied, waiting, pinned, long">
          <ClipboardRowList inset className="w-[340px]">
            <ClipboardRow
              kind="text"
              title="Pasta, 8 minutes"
              device="Sam’s phone"
              inline
              selected
              copied
            />
            <ClipboardRow
              kind="link"
              title="recipes.example/pasta"
              inline
              waiting
            />
            <ClipboardRow
              kind="text"
              title="Pick up the parcel from next door"
              device="Sam’s phone"
              when="2 h"
              inline
              pinned
            />
            <ClipboardRow
              kind="text"
              title="Dinner on Saturday: starters, a pasta main, then fruit and cheese, and ask Jo about the wine"
              device="This computer"
              when="3 h"
              inline
            />
          </ClipboardRowList>
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

export const ThePreviewByKind: Story = {
  name: "The preview, by kind",
  render: () => (
    <OnPlain>
      <Cells align="top">
        <Cell caption="Text">
          <Pane>
            <ClipboardPreview {...pasta} />
          </Pane>
        </Cell>
        <Cell caption="A long text: scrolls inside">
          <Pane>
            <ClipboardPreview {...longPreview} />
          </Pane>
        </Cell>
        <Cell caption="A link">
          <Pane>
            <ClipboardPreview {...linkPreview} />
          </Pane>
        </Cell>
        <Cell caption="An image">
          <Pane>
            <ClipboardPreview {...imagePreview} />
          </Pane>
        </Cell>
        <Cell caption="Code">
          <Pane>
            <ClipboardPreview {...codePreview} />
          </Pane>
        </Cell>
      </Cells>
    </OnPlain>
  ),
};

export const ThePreviewInEachState: Story = {
  name: "The preview, in each state",
  render: () => (
    <OnPlain>
      <Cells align="top">
        <Cell caption="Pinned">
          <Pane>
            <ClipboardPreview {...pasta} pinned />
          </Pane>
        </Cell>
        <Cell caption="Copied, for a moment">
          <Pane>
            <ClipboardPreview {...pasta} copied />
          </Pane>
        </Cell>
        <Cell caption="Waiting to send">
          <Pane>
            <ClipboardPreview {...pasta} waiting />
          </Pane>
        </Cell>
        <Cell caption="From another device">
          <Pane>
            <ClipboardPreview
              {...pasta}
              label="Text, from another device"
              facts={[
                fact(
                  "Copied on",
                  <ClipboardSource icon={DeviceMobile}>
                    Sam’s phone
                  </ClipboardSource>,
                ),
                fact("When", "Today, 09:41"),
                fact("Size", "41 characters"),
              ]}
            />
          </Pane>
        </Cell>
      </Cells>
    </OnPlain>
  ),
};

// The window's body: the list on the left, the preview on the right.
function WindowBody({
  selected,
  copied,
  preview,
}: {
  selected: number;
  copied?: number;
  preview: ClipboardPreviewProps;
}) {
  return (
    <div className="flex min-h-[0] flex-1 gap-2">
      <LauncherList
        selected={selected}
        copied={copied}
        className="w-[300px] flex-none overflow-hidden"
      />
      <Surface className="flex min-w-[0] flex-1 flex-col overflow-hidden">
        <ClipboardPreview {...preview} />
      </Surface>
    </div>
  );
}

export const ListAndPreviewInTheLauncher: Story = {
  name: "List and preview in the launcher",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A text, highlighted">
        <Window width={800} height={380}>
          <WindowBody selected={0} preview={pasta} />
        </Window>
      </Cell>
      <Cell caption="An image, highlighted">
        <Window width={800} height={380}>
          <WindowBody selected={2} preview={imagePreview} />
        </Window>
      </Cell>
      <Cell caption="After Enter: Copied">
        <Window width={800} height={380}>
          <WindowBody
            selected={0}
            copied={0}
            preview={{ ...pasta, copied: true }}
          />
        </Window>
      </Cell>
      <Cell caption="Code, pinned">
        <Window width={800} height={380}>
          <WindowBody selected={3} preview={{ ...codePreview, pinned: true }} />
        </Window>
      </Cell>
    </OnBackdrop>
  ),
};

export const TheListOnAPhone: Story = {
  name: "The list on a phone",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="The list: copied, pinned, waiting, from another device">
        <Phone width={340} height={640}>
          <PlainList>
            <ClipboardRow {...parcel} selected copied />
            <ClipboardRow {...recipe} deviceIcon={Desktop} pinned />
            <ClipboardRow
              kind="image"
              title="Image, 1200 × 800"
              waiting
              device="Kitchen tablet"
            />
            <ClipboardRow {...gitSwitch} deviceIcon={Desktop} />
            <ClipboardRow {...secret} deviceIcon={Desktop} />
          </PlainList>
          <Glass className="rounded-lg px-3 py-2">
            <span className="type-label text-text-2">
              Items arrive through the Share action. The phone cannot copy in
              the background.
            </span>
          </Glass>
        </Phone>
      </Cell>
    </OnBackdrop>
  ),
};

export const NothingCopiedYet: Story = {
  name: "Nothing copied yet",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="On a phone">
        <Phone width={340} height={480}>
          <Surface className="flex h-[340px]">
            <Quiet>
              Nothing copied yet. Share something to this phone, or copy on your
              computer.
            </Quiet>
          </Surface>
        </Phone>
      </Cell>
      <Cell caption="In the launcher: the narrow window, no preview (stand-in, this page only)">
        <Window width={420} height={260} withHints={false}>
          <Quiet>Nothing copied yet. What you copy shows here.</Quiet>
        </Window>
      </Cell>
    </OnBackdrop>
  ),
};

export const TheSheetOnTouch: Story = {
  name: "The sheet on touch",
  render: () => (
    <OnBackdrop align="top">
      <SheetOnPhone caption="A link" {...linkSheet} />
      <SheetOnPhone caption="A text" {...textSheet} />
      <SheetOnPhone caption="An image" {...imageSheet} />
      <SheetOnPhone
        caption="A long text: scrolls inside"
        entryId="entry-dinner"
        kind="text"
        label="Text"
        device="This phone"
        when="3 h ago"
        text={longText}
        facts="Text · 312 characters, 14 lines"
      />
      <SheetOnPhone
        caption="Pinned: Unpin"
        entryId="entry-parcel-pinned"
        kind="text"
        label="Text"
        device="Sam’s phone"
        when="14 min ago"
        text="Pick up the parcel from next door."
        facts="Text · 33 characters · Pinned"
        copyable
        pinned
      />
    </OnBackdrop>
  ),
};

export const TheSheetWhileHomeCannotBeReached: Story = {
  name: "The sheet while home cannot be reached",
  render: () => (
    <OnBackdrop align="top">
      <SheetOnPhone
        caption="Send to a device is off"
        {...linkSheet}
        sendDisabled
      />
    </OnBackdrop>
  ),
};

// A hidden item's preview with its own Show and Hide.
function HiddenPreview({ initiallyShown }: { initiallyShown?: boolean }) {
  const [shown, setShown] = useState(Boolean(initiallyShown));
  return (
    <Pane>
      <ClipboardPreview
        entryId="entry-door-code"
        kind="hidden"
        label="Hidden text"
        text="door code 4821"
        facts={hiddenFacts}
        note="Copied from a password manager. It is not synced."
        shown={shown}
        onShownChange={setShown}
      />
    </Pane>
  );
}

export const AHiddenItem: Story = {
  name: "A hidden item",
  render: () => (
    <OnPlain>
      <Cells align="top">
        <Cell caption="Preview: hidden">
          <HiddenPreview />
        </Cell>
        <Cell caption="Preview: shown">
          <HiddenPreview initiallyShown />
        </Cell>
        <SheetOnPhone
          caption="Sheet: hidden, Send is off"
          entryId="entry-door-code"
          kind="hidden"
          label="Hidden text"
          device="Alex’s desktop"
          when="2 h ago"
          text="door code 4821"
          facts="Text · kept on that computer only"
          sendDisabled
        />
      </Cells>
    </OnPlain>
  ),
};

export const CopiedHtml: Story = {
  name: "Copied HTML",
  render: () => (
    <OnPlain>
      <Cells align="top">
        <Cell caption="Formatted text, shown as plain text">
          <Pane>
            <ClipboardPreview
              entryId="entry-html"
              kind="code"
              label="Formatted text"
              text="<p>Pasta, <b>8 minutes</b>. Salt the water first.</p>"
              note="Shown as plain text. The formatting is not drawn."
              noteFirst
              facts={[
                fact("Copied on", "Alex’s desktop"),
                fact("When", "Today, 09:30"),
                fact("Size", "58 characters"),
              ]}
            />
          </Pane>
        </Cell>
      </Cells>
    </OnPlain>
  ),
};

export const WherePinnedItemsSit: Story = {
  name: "Where pinned items sit",
  render: () => (
    <OnGlass>
      <Cells align="top">
        <Cell caption="The mark only">
          <ClipboardRowList inset className="w-[340px]">
            <ClipboardRow
              kind="text"
              title="Pasta, 8 minutes"
              device="Sam’s phone"
              when="now"
              inline
              selected
            />
            <ClipboardRow
              kind="link"
              title="recipes.example/pasta"
              device="Alex’s desktop"
              when="4 m"
              inline
              pinned
            />
            <ClipboardRow
              kind="text"
              title="Pick up the parcel from next door"
              device="Sam’s phone"
              when="2 h"
              inline
              pinned
            />
          </ClipboardRowList>
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

// One density: a row and a preview. The density is set by its own class.
function InDensity({
  density,
  rowCaption,
  previewCaption,
}: {
  density: "roomy" | "compact";
  rowCaption: string;
  previewCaption: string;
}) {
  return (
    <div className={cx(density, "text-text")}>
      <OnPlain>
        <Cells align="top">
          <Cell caption={rowCaption} width={340}>
            <PlainList>
              <ClipboardRow {...parcel} selected copied />
              <ClipboardRow {...tabletImage} pinned />
            </PlainList>
          </Cell>
          <Cell caption={previewCaption}>
            <Pane>
              <ClipboardPreview {...imagePreview} />
            </Pane>
          </Cell>
        </Cells>
      </OnPlain>
    </div>
  );
}

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <div className="flex flex-col gap-4">
      <InDensity
        density="roomy"
        rowCaption="Roomy row"
        previewCaption="Roomy preview"
      />
      <InDensity
        density="compact"
        rowCaption="Compact row"
        previewCaption="Compact preview"
      />
    </div>
  ),
};

// Sample art for a real image: inline SVG, no file and no network.
const svgUri = (body: string) =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 200">${body}</svg>`,
  )}`;
const sampleArt = svgUri(
  '<rect width="300" height="200" fill="#9ec5e8"/><circle cx="220" cy="55" r="26" fill="#f5d36b"/><path d="M0 200V140L80 80L150 150L210 100L300 160V200Z" fill="#4f8a5b"/>',
);
const sampleArtSquare = svgUri(
  '<rect width="300" height="200" fill="#e8b49e"/><rect x="60" y="30" width="180" height="140" rx="16" fill="#8a4f6a"/><circle cx="150" cy="100" r="40" fill="#f0e2d0"/>',
);

// Each hidden entry has its own Show and Hide: switching entries masks again.
function HiddenSwitcher() {
  const [entry, setEntry] = useState<"a" | "b">("a");
  const next = entry === "a" ? "b" : "a";
  return (
    <Pane>
      <ClipboardPreview
        entryId={`entry-secret-${entry}`}
        kind="hidden"
        label="Hidden text"
        text={entry === "a" ? "door code 4821" : "wifi key 7-7-3"}
        facts={hiddenFacts}
        note="Copied from a password manager. It is not synced."
      />
      <Button size="small" onClick={() => setEntry(next)}>
        Next hidden item
      </Button>
    </Pane>
  );
}

export const RealPictures: Story = {
  name: "Real pictures",
  render: () => (
    <OnPlain>
      <Cells align="top">
        <Cell caption="Rows with a thumbnail, and one without" width={340}>
          <PlainList>
            <ClipboardRow {...tabletImage} imageSrc={sampleArt} />
            <ClipboardRow {...squareImage} imageSrc={sampleArtSquare} pinned />
            <ClipboardRow {...tabletImage} when="2 h ago" />
          </PlainList>
        </Cell>
        <Cell caption="Preview with the picture">
          <Pane>
            <ClipboardPreview {...imagePreview} imageSrc={sampleArt} />
          </Pane>
        </Cell>
        <SheetOnPhone
          caption="Sheet with the picture"
          {...imageSheet}
          imageSrc={sampleArt}
        />
        <Cell caption="Switching hidden items masks again">
          <HiddenSwitcher />
        </Cell>
      </Cells>
    </OnPlain>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnBackdrop align="top">
      <SheetOnPhone
        caption="The sheet, no blur"
        fallback="no-blur"
        {...textSheet}
      />
      <Cell caption="The window, no blur">
        <Window width={760} height={340} fallback="no-blur">
          <WindowBody selected={0} preview={pasta} />
        </Window>
      </Cell>
    </OnBackdrop>
  ),
};
