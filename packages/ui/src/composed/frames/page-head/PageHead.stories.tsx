import { DeviceTablet } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { CSSProperties, ReactNode } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Chip } from "../../../core/chip/Chip";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { Cell } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { PageHead, PageHeadCharacter } from "./PageHead";

const meta: Meta<typeof PageHead> = {
  title: "Composed/Page head",
  component: PageHead,
};
export default meta;
type Story = StoryObj<typeof PageHead>;

const device = ["Devices", "Kitchen tablet"];
const tabletSentence =
  "How this tablet listens, what it shows when idle and who can use it.";
const tabletMark = (
  <IconBox large>
    <Icon icon={DeviceTablet} />
  </IconBox>
);

// One head on the plain page, with its name under it.
function Head({
  caption,
  width = 720,
  children,
}: {
  caption: string;
  width?: number;
  children: ReactNode;
}) {
  return (
    <div className="w-full" style={{ maxWidth: width }}>
      <Cell caption={caption}>
        <div className="w-full">{children}</div>
      </Cell>
    </div>
  );
}

// A small screen with no glass: the page's own `.slice`.
function Slice({
  width,
  height,
  children,
}: {
  width: number;
  height: number;
  children: ReactNode;
}) {
  const size: CSSProperties = { width, height };
  return (
    <div
      className="relative max-w-full flex-none overflow-hidden rounded-lg border border-solid border-line bg-bg"
      style={size}
    >
      <div className="flex flex-col gap-2 px-4 pt-3">{children}</div>
    </div>
  );
}

function Stack({ children }: { children: ReactNode }) {
  return <div className="flex w-full flex-col gap-4">{children}</div>;
}

function Plain() {
  return (
    <Stack>
      <Head caption="Path, title and sentence">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
        />
      </Head>
      <Head caption="One level down from another area">
        <PageHead
          path={["Assistants", "Juno"]}
          title="Juno"
          sentence="Its voice, its wake word and what it may do."
        />
      </Head>
    </Stack>
  );
}

function Leading() {
  return (
    <Stack>
      <Head caption="Icon box">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          leading={tabletMark}
        />
      </Head>
      <Head caption="Avatar">
        <PageHead
          path={["People", "Maya"]}
          title="Maya"
          sentence="Her name, her accent and the devices she uses."
          leading={
            <Avatar size={44} className="accent-ember">
              M
            </Avatar>
          }
        />
      </Head>
      <Head caption="The character, whole">
        <PageHead
          path={["Assistants", "Juno"]}
          title="Juno"
          sentence="Its voice, its wake word and what it may do."
          leading={<PageHeadCharacter className="accent-aurora" />}
        />
      </Head>
    </Stack>
  );
}

function Status() {
  return (
    <Stack>
      <Head caption="Online">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          leading={tabletMark}
          status={
            <Chip kind="success" dot>
              Online
            </Chip>
          }
        />
      </Head>
      <Head caption="Needs a look">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          leading={tabletMark}
          status={
            <Chip kind="warning" dot>
              Update ready
            </Chip>
          }
        />
      </Head>
      <Head caption="Not reachable">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          leading={tabletMark}
          status={<Chip dot>Offline</Chip>}
        />
      </Head>
    </Stack>
  );
}

function Waiting() {
  return (
    <Stack>
      <Head caption="Two changes waiting">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          waitingCount={2}
        />
      </Head>
      <Head caption="With a status, one change">
        <PageHead
          path={device}
          title="Kitchen tablet"
          sentence={tabletSentence}
          leading={tabletMark}
          status={
            <Chip kind="success" dot>
              Online
            </Chip>
          }
          waitingCount={1}
        />
      </Head>
    </Stack>
  );
}

function LongWords() {
  return (
    <Head caption="A long path, title and sentence" width={560}>
      <PageHead
        path={[
          "Devices",
          "Living room and hallway",
          "Kitchen tablet by the window, second floor",
        ]}
        title="Kitchen tablet by the window on the second floor of the house"
        sentence="How this tablet listens, what it shows while nobody is near it, which people may use it, when it dims at night and how it follows the settings of the household. Anything you change here is kept on this device until you save."
        leading={tabletMark}
        status={
          <Chip kind="success" dot>
            Online
          </Chip>
        }
        waitingCount={2}
      />
    </Head>
  );
}

function TwoSettings() {
  return (
    <Surface>
      <Setting
        title="Listen for the wake word"
        description={"Juno answers to “Hey Juno”."}
      >
        <Toggle aria-label="Listen for the wake word" defaultChecked />
      </Setting>
      <Setting
        title="Show timers on the idle screen"
        description="Under the clock."
      >
        <Toggle aria-label="Show timers on the idle screen" defaultChecked />
      </Setting>
    </Surface>
  );
}

function Narrow() {
  return (
    <Slice width={320} height={300}>
      {/* A stand-in for the top bar, which is its own component. */}
      <Glass className="mx-1 flex h-control items-center justify-center rounded-full type-body-strong text-text">
        Kitchen tablet
      </Glass>
      <PageHead narrow title="Kitchen tablet" sentence={tabletSentence} />
      <TwoSettings />
    </Slice>
  );
}

function WaitingHead() {
  return (
    <PageHead
      path={device}
      title="Kitchen tablet"
      sentence={tabletSentence}
      leading={<PageHeadCharacter className="accent-aurora" />}
      status={
        <Chip kind="success" dot>
          Online
        </Chip>
      }
      waitingCount={2}
    />
  );
}

function Density() {
  return (
    <Stack>
      <Head caption="Roomy">
        <WaitingHead />
      </Head>
      <div className="compact w-full">
        <Head caption="Compact">
          <WaitingHead />
        </Head>
      </div>
    </Stack>
  );
}

function OnPage() {
  return (
    <Slice width={680} height={330}>
      <PageHead
        path={device}
        title="Kitchen tablet"
        sentence={tabletSentence}
        leading={tabletMark}
        status={
          <Chip kind="success" dot>
            Online
          </Chip>
        }
        waitingCount={2}
      />
      <TwoSettings />
    </Slice>
  );
}

const sections: [string, () => ReactNode][] = [
  ["Plain", Plain],
  ["With something in front", Leading],
  ["With a status", Status],
  ["With the waiting count", Waiting],
  ["Long words", LongWords],
  ["On a narrow screen", Narrow],
  ["Roomy and compact", Density],
  ["On a page", OnPage],
];

export const WholePage: Story = {
  name: "Whole page",
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-8">
      {sections.map(([title, Section]) => (
        <section key={title} className="flex flex-col gap-3">
          <h3 className="m-[0] type-body-strong">{title}</h3>
          <Section />
        </section>
      ))}
    </div>
  ),
};

export const PlainHead: Story = { name: "Plain", render: Plain };
export const WithSomethingInFront: Story = {
  name: "With something in front",
  render: Leading,
};
export const WithAStatus: Story = { name: "With a status", render: Status };
export const WithTheWaitingCount: Story = {
  name: "With the waiting count",
  render: Waiting,
};
export const LongWordsHead: Story = { name: "Long words", render: LongWords };
export const OnANarrowScreen: Story = {
  name: "On a narrow screen",
  render: Narrow,
};
export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: Density,
};
export const OnAPage: Story = { name: "On a page", render: OnPage };
