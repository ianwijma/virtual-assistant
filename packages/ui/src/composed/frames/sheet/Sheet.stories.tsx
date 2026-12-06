import {
  Bell,
  ChatCircle,
  Clipboard,
  House,
  ListChecks,
  Microphone,
  PhoneDisconnect,
  Plus,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Character } from "../../../core/avatar/Avatar";
import { Button } from "../../../core/button/Button";
import { Checkbox } from "../../../core/checkbox/Checkbox";
import { Field } from "../../../core/field/Field";
import { Icon } from "../../../core/icon/Icon";
import { RoundButton } from "../../../core/round-button/RoundButton";
import { List, Row, RowTime } from "../../../core/row/Row";
import { Card } from "../card/Card";
import { LeaveSheetLayer } from "../leave-sheet/LeaveSheet";
import { Captioned, Stage, Viewport } from "../story/Viewport";
import { stillStates } from "../story/stillStates";
import { Sheet, SheetLayer } from "./Sheet";

const meta: Meta<typeof Sheet> = {
  title: "Composed/Sheet",
  component: Sheet,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof Sheet>;

const touch = () => undefined;

// The page behind a sheet: three cards, the first lifted into the sheet.
function Behind({ lifted }: { lifted?: boolean }) {
  return (
    <List kind="float" className="absolute inset-x-3 top-3">
      <Card
        lifted={lifted}
        leading={<Icon icon={Timer} />}
        title="Pasta"
        description="Ends at 18:40"
        end={<Button size="small">Pause</Button>}
        onClick={touch}
      />
      <Card
        leading={<Icon icon={ListChecks} />}
        title="Shopping list"
        description="Sam added milk"
        end={<RowTime>1 h</RowTime>}
        onClick={touch}
      />
      <Card
        leading={<Icon icon={Bell} />}
        title="Bin day is tomorrow"
        description="Reminder, 08:00"
        end={<RowTime>now</RowTime>}
        onClick={touch}
      />
    </List>
  );
}

// Where blur is not possible the dim layer stays and the sheet is solid.
const noBlurLayer = "[&>[aria-hidden]]:backdrop-filter-none!";
const noBlurSheet = "bg-glass-solid! backdrop-filter-none!";

function pasta(ringing?: boolean) {
  return {
    title: (
      <>
        <Icon icon={Timer} />
        <span>Pasta</span>
      </>
    ),
    children: (
      <div className="type-display tracking-[-.02em] tabular-nums">
        {ringing ? "00:00" : "04:32"}
      </div>
    ),
    actions: ringing ? (
      <>
        <Button kind="primary">Stop</Button>
        <Button>+1 minute</Button>
        <Button kind="quiet">Restart</Button>
      </>
    ) : (
      <>
        <Button>Pause</Button>
        <Button>+1 minute</Button>
        <Button kind="quiet">Cancel</Button>
      </>
    ),
  };
}

function CardSheet({
  ringing,
  className,
}: {
  ringing?: boolean;
  className?: string;
}) {
  return <Sheet onClose={touch} className={className} {...pasta(ringing)} />;
}

function FormSheet({ changed }: { changed?: boolean }) {
  return (
    <Sheet
      kind="form"
      onClose={touch}
      title="New timer"
      actions={
        <Button kind="primary" size="large" block>
          Start
        </Button>
      }
    >
      <div className="flex flex-col gap-4">
        <Field label="Name" defaultValue="Pasta" changed={changed} />
        <Field label="Length" type="number" unit="minutes" defaultValue="8" />
      </div>
    </Sheet>
  );
}

// A wide screen over a narrow one, each with its caption.
function WideAndNarrow({
  wide,
  narrow,
  lifted,
}: {
  wide: ReactNode;
  narrow: ReactNode;
  lifted?: boolean;
}) {
  return (
    <div className="flex flex-col gap-4">
      <Captioned caption="Wide">
        <Viewport width="100%" height={380}>
          <Behind lifted={lifted} />
          {wide}
        </Viewport>
      </Captioned>
      <Captioned caption="Narrow">
        <Viewport width={300} height={460}>
          <Behind lifted={lifted} />
          {narrow}
        </Viewport>
      </Captioned>
    </div>
  );
}

function CardSheetMiddle() {
  return (
    <WideAndNarrow
      lifted
      wide={
        <SheetLayer still>
          <CardSheet />
        </SheetLayer>
      }
      narrow={
        <SheetLayer still>
          <CardSheet />
        </SheetLayer>
      }
    />
  );
}

function TimerRinging() {
  return (
    <Captioned caption="Ringing">
      <Viewport width={300} height={460}>
        <Behind lifted />
        <SheetLayer still>
          <CardSheet ringing />
        </SheetLayer>
      </Viewport>
    </Captioned>
  );
}

function FormSheets() {
  return (
    <WideAndNarrow
      wide={
        <SheetLayer still>
          <FormSheet />
        </SheetLayer>
      }
      narrow={
        <SheetLayer still>
          <FormSheet />
        </SheetLayer>
      }
    />
  );
}

function LowerSheet() {
  return (
    <Viewport width={300} height={460}>
      <Behind />
      <SheetLayer still lower>
        <Sheet lower title="All areas" onClose={touch}>
          <List kind="inset">
            <Row
              selected
              leading={<Icon icon={House} />}
              title="Overview"
              onClick={touch}
            />
            <Row
              leading={<Icon icon={ChatCircle} />}
              title="Chat"
              onClick={touch}
            />
            <Row
              leading={<Icon icon={ListChecks} />}
              title="Lists"
              onClick={touch}
            />
            <Row
              leading={<Icon icon={Clipboard} />}
              title="Clipboard"
              onClick={touch}
            />
          </List>
        </Sheet>
      </SheetLayer>
    </Viewport>
  );
}

function DuringACall() {
  return (
    <Viewport width={300} height={560}>
      <div className="absolute inset-x-[0] top-[18px] flex flex-col items-center gap-[2px] text-center">
        <span className="type-body-strong">Juno</span>
        <span className="type-label text-text-2">Listening · 02:14</span>
      </div>
      <div className="absolute inset-x-[0] top-[70px] flex justify-center accent-aurora">
        <Character size={104} />
      </div>
      <div className="absolute inset-x-[0] bottom-5 flex justify-center gap-5">
        <RoundButton icon={<Icon icon={Microphone} />} caption="Mute" />
        <RoundButton icon={<Icon icon={ChatCircle} />} caption="Chat" />
        <RoundButton
          kind="end"
          icon={<Icon icon={PhoneDisconnect} />}
          caption="End"
        />
      </div>
      <SheetLayer
        still
        className="items-end! pb-[calc(var(--s-16)+var(--s-12))]!"
      >
        <CardSheet />
      </SheetLayer>
    </Viewport>
  );
}

const shopping = [
  "Bread",
  "Milk",
  "Pasta",
  "Tomatoes",
  "Basil",
  "Olive oil",
  "Coffee",
  "Apples",
  "Rice",
  "Eggs",
];

function Scrolling() {
  return (
    <Viewport width={300} height={460}>
      <Behind lifted />
      <SheetLayer still>
        <Sheet
          onClose={touch}
          title={
            <>
              <Icon icon={ListChecks} />
              <span>Shopping</span>
            </>
          }
        >
          <div className="flex flex-col">
            {shopping.map((name, place) => (
              <Checkbox
                key={name}
                defaultChecked={place < 2}
                className="min-h-control-sm!"
              >
                {name}
              </Checkbox>
            ))}
            <div className="type-body flex min-h-control-sm items-center gap-3 text-text-2">
              <Icon icon={Plus} />
              Add an item
            </div>
          </div>
        </Sheet>
      </SheetLayer>
    </Viewport>
  );
}

function WithoutBlur() {
  return (
    <WideAndNarrow
      lifted
      wide={
        <SheetLayer still className={noBlurLayer}>
          <CardSheet className={noBlurSheet} />
        </SheetLayer>
      }
      narrow={
        <SheetLayer still className={noBlurLayer}>
          <CardSheet className={noBlurSheet} />
        </SheetLayer>
      }
    />
  );
}

const leaveLayer = "z-[6]!";

function AsksBeforeItCloses() {
  const asking = (
    <LeaveSheetLayer still changes={["Name"]} className={leaveLayer} />
  );
  return (
    <WideAndNarrow
      wide={
        <>
          <SheetLayer still>
            <FormSheet changed />
          </SheetLayer>
          {asking}
        </>
      }
      narrow={
        <>
          <SheetLayer still>
            <FormSheet changed />
          </SheetLayer>
          {asking}
        </>
      }
    />
  );
}

const sections: { name: string; body: ReactNode }[] = [
  { name: "Card sheet, in the middle", body: <CardSheetMiddle /> },
  { name: "A timer in its sheet", body: <TimerRinging /> },
  { name: "Form sheet", body: <FormSheets /> },
  { name: "Lower sheet", body: <LowerSheet /> },
  { name: "During a call", body: <DuringACall /> },
  { name: "Content that scrolls", body: <Scrolling /> },
  { name: "Where blur is not possible", body: <WithoutBlur /> },
  { name: "Asks before it closes", body: <AsksBeforeItCloses /> },
];

function story(name: string): Story {
  const section = sections.find((one) => one.name === name);
  if (!section) throw new Error(name);
  return {
    name,
    render: () => <Stage ground="bare">{section.body}</Stage>,
  };
}

export const WholePage: Story = {
  name: "Whole page",
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-6">
      {sections.map((section) => (
        <section key={section.name} className="flex flex-col gap-2">
          <h2 className="type-body-strong">{section.name}</h2>
          <Stage ground="bare">{section.body}</Stage>
        </section>
      ))}
    </div>
  ),
};

export const CardSheetInTheMiddle = story("Card sheet, in the middle");
export const ATimerInItsSheet = story("A timer in its sheet");
export const FormSheetStory = story("Form sheet");
export const LowerSheetStory = story("Lower sheet");
export const DuringACallStory = story("During a call");
export const ContentThatScrolls = story("Content that scrolls");
export const WhereBlurIsNotPossible = story("Where blur is not possible");
export const AsksBeforeItClosesStory = story("Asks before it closes");
