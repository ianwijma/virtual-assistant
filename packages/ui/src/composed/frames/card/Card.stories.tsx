import { Bell, ListChecks, Plus, Sparkle, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Bubble, Chat } from "../../../core/bubble/Bubble";
import { Button } from "../../../core/button/Button";
import { Checkbox } from "../../../core/checkbox/Checkbox";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { List, RowTime } from "../../../core/row/Row";
import { Glass, Surface } from "../../../core/surface/Surface";
import { Captioned, Stage } from "../story/Viewport";
import { stillStates } from "../story/stillStates";
import { Card, type CardProps, LargeCard } from "./Card";

const meta: Meta<typeof Card> = {
  title: "Composed/Card",
  component: Card,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof Card>;

const touch = () => undefined;

const pause = <Button size="small">Pause</Button>;
const timerIcon = <Icon icon={Timer} />;
const bellIcon = <Icon icon={Bell} />;
const listIcon = <Icon icon={ListChecks} />;

function PastaCard(props: Partial<CardProps>) {
  return (
    <Card
      leading={timerIcon}
      title="Pasta"
      description="Ends at 18:40"
      end={pause}
      onClick={touch}
      {...props}
    />
  );
}

function BinCard(props: Partial<CardProps>) {
  return (
    <Card
      leading={bellIcon}
      title="Bin day is tomorrow"
      description="Reminder, 08:00"
      end={<RowTime>now</RowTime>}
      onClick={touch}
      {...props}
    />
  );
}

function ShoppingCard(props: Partial<CardProps>) {
  return (
    <Card
      leading={listIcon}
      title="Shopping list"
      description="Sam added milk"
      end={<RowTime>1 h</RowTime>}
      onClick={touch}
      {...props}
    />
  );
}

function AskCard(props: Partial<CardProps>) {
  return (
    <Card
      leading={<Icon icon={Sparkle} />}
      title="Add milk to the shopping list?"
      description="Juno asks"
      end={
        <>
          <Button size="small" kind="primary">
            Add
          </Button>
          <Button size="small">No</Button>
        </>
      }
      onClick={touch}
      {...props}
    />
  );
}

function RowCards() {
  return (
    <List kind="float" className="max-w-[520px]">
      <PastaCard />
      <AskCard fresh />
      <BinCard />
    </List>
  );
}

// The decided rule: a card shows an icon, never the character.
function WithFigure() {
  const mark = (
    <IconBox accent>
      <Icon icon={Sparkle} small />
    </IconBox>
  );
  return (
    <List kind="float" className="max-w-[520px]">
      <Card
        fresh
        leading={mark}
        title="Your list is ready"
        description="Juno, shopping, 4 items"
        end={<Button size="small">Open</Button>}
        onClick={touch}
      />
      <Card
        leading={mark}
        title="Dinner is at 19:00"
        description="Juno"
        end={<RowTime>2 min</RowTime>}
        onClick={touch}
      />
    </List>
  );
}

function PlainAndChat() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="Plain, inside a glass column">
        <Glass className="flex w-[340px] flex-col gap-2 p-3">
          <PastaCard plain />
          <Card
            plain
            fresh
            leading={<Icon icon={Sparkle} />}
            title="Add milk?"
            description="Juno asks"
            end={
              <>
                <Button size="small" kind="primary">
                  Add
                </Button>
                <Button size="small">No</Button>
              </>
            }
            onClick={touch}
          />
          <ShoppingCard plain />
        </Glass>
      </Captioned>
      <div className="min-w-[300px] max-w-[420px] flex-1">
        <Captioned caption="Inline in a chat">
          <Surface className="p-3">
            <Chat>
              <Bubble side="me">Set a timer for pasta, 8 minutes</Bubble>
              <Bubble>Done. Eight minutes, ending at 18:40.</Bubble>
              <PastaCard inChat />
            </Chat>
          </Surface>
        </Captioned>
      </div>
    </div>
  );
}

function Ticks() {
  return (
    <div className="flex flex-col">
      <Checkbox defaultChecked className="min-h-control-sm!">
        Bread
      </Checkbox>
      <Checkbox className="min-h-control-sm!">Milk</Checkbox>
      <Checkbox className="min-h-control-sm!">Pasta</Checkbox>
      <div className="type-body flex min-h-control-sm items-center gap-3 text-text-2">
        <Icon icon={Plus} />
        Add an item
      </div>
    </div>
  );
}

const timerButtons = (first: string) => (
  <div className="flex gap-2 [&>*]:min-w-[0] [&>*]:flex-1">
    <Button>{first}</Button>
    <Button>+1 minute</Button>
    <Button kind="quiet">Cancel</Button>
  </div>
);

function LargeInPlace() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="A timer, in a list">
        <List kind="float" className="w-[340px]">
          <BinCard />
          <LargeCard
            icon={timerIcon}
            title="Pasta"
            time="now"
            number="04:32"
            fresh
          >
            {timerButtons("Pause")}
          </LargeCard>
          <ShoppingCard />
        </List>
      </Captioned>
      <Captioned caption="A checklist, in a glass column">
        <Glass className="flex w-[340px] flex-col gap-2 p-3">
          <LargeCard plain fresh icon={listIcon} title="Shopping" time="now">
            <Ticks />
          </LargeCard>
          <BinCard plain />
        </Glass>
      </Captioned>
    </div>
  );
}

function TimerStates() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="Running">
        <div className="w-[340px]">
          <LargeCard icon={timerIcon} title="Pasta" time="now" number="04:32">
            {timerButtons("Pause")}
          </LargeCard>
        </div>
      </Captioned>
      <Captioned caption="Paused">
        <div className="w-[340px]">
          <LargeCard
            icon={timerIcon}
            title="Pasta"
            time="paused"
            number="04:32"
          >
            {timerButtons("Resume")}
          </LargeCard>
        </div>
      </Captioned>
      <Captioned caption="Ringing">
        <div className="w-[340px]">
          <LargeCard icon={timerIcon} title="Pasta" time="now" number="00:00">
            <div className="flex gap-2 [&>*]:min-w-[0] [&>*]:flex-1">
              <Button kind="primary">Stop</Button>
              <Button>+1 minute</Button>
              <Button kind="quiet">Restart</Button>
            </div>
          </LargeCard>
        </div>
      </Captioned>
    </div>
  );
}

function States() {
  return (
    <div className="grid grid-cols-2 gap-x-4 gap-y-3 max-md:grid-cols-1">
      <Captioned caption="Rest">
        <PastaCard />
      </Captioned>
      <Captioned caption="Pointed at">
        <PastaCard data-state="hover" />
      </Captioned>
      <Captioned caption="Pressed">
        <PastaCard data-state="pressed" />
      </Captioned>
      <Captioned caption="Focus">
        <PastaCard data-state="focus" />
      </Captioned>
      <Captioned caption="New">
        <PastaCard fresh />
      </Captioned>
      <Captioned caption="Dimmed, settled">
        <Card
          dimmed
          leading={timerIcon}
          title="Pasta"
          description="Done at 18:40"
          end={<RowTime>12 min</RowTime>}
          onClick={touch}
        />
      </Captioned>
      <Captioned caption="Lifted into a sheet, the outline">
        <PastaCard lifted />
      </Captioned>
      <Captioned caption="Waiting to send">
        <Card
          waiting
          leading={listIcon}
          title="Milk"
          end={<RowTime>now</RowTime>}
          onClick={touch}
        />
      </Captioned>
    </div>
  );
}

function Density() {
  const cards = (
    <List kind="float" className="max-w-[520px]">
      <PastaCard />
      <Card
        fresh
        leading={
          <IconBox accent>
            <Icon icon={Sparkle} small />
          </IconBox>
        }
        title="Your list is ready"
        description="Juno"
        end={<Button size="small">Open</Button>}
        onClick={touch}
      />
    </List>
  );
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="Roomy">{cards}</Captioned>
      </Stage>
      <Stage ground="bare" className="compact">
        <Captioned caption="Compact">{cards}</Captioned>
      </Stage>
    </div>
  );
}

const pseudo = {
  hover: ['[data-state="hover"]'],
  active: ['[data-state="pressed"]'],
  // The ring belongs to the card's own button, not to the small ones in it.
  focusVisible: ['[data-state="focus"] > button'],
};

const sections: { name: string; body: ReactNode; own?: boolean }[] = [
  { name: "Row cards", body: <RowCards /> },
  { name: "With the figure", body: <WithFigure /> },
  { name: "Plain, and in a chat", body: <PlainAndChat /> },
  { name: "Large in place", body: <LargeInPlace /> },
  { name: "A timer in its three states", body: <TimerStates /> },
  { name: "States", body: <States /> },
  { name: "Roomy and compact", body: <Density />, own: true },
];

function story(name: string): Story {
  const section = sections.find((one) => one.name === name);
  if (!section) throw new Error(name);
  return {
    name,
    parameters: { pseudo },
    render: () =>
      section.own ? (
        <div>{section.body}</div>
      ) : (
        <Stage ground="bare">{section.body}</Stage>
      ),
  };
}

export const WholePage: Story = {
  name: "Whole page",
  parameters: { pseudo },
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-6">
      {sections.map((section) => (
        <section key={section.name} className="flex flex-col gap-2">
          <h2 className="type-body-strong">{section.name}</h2>
          {section.own ? (
            section.body
          ) : (
            <Stage ground="bare">{section.body}</Stage>
          )}
        </section>
      ))}
    </div>
  ),
};

export const RowCardsStory = story("Row cards");
export const WithTheFigure = story("With the figure");
export const PlainAndInAChat = story("Plain, and in a chat");
export const LargeInPlaceStory = story("Large in place");
export const ATimerInItsThreeStates = story("A timer in its three states");
export const StatesStory = story("States");
export const RoomyAndCompact = story("Roomy and compact");
