import { Envelope, Globe, LockSimple, Users } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { ChoiceChip } from "../../../core/chip/Chip";
import { Code } from "../../../core/code/Code";
import { Field } from "../../../core/field/Field";
import { Link } from "../../../core/link/Link";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Backdrop } from "../../../core/surface/Surface";
import {
  type Greeting,
  SetupChoice,
  SetupChoices,
  SetupFields,
  SetupPane,
  SetupScreen,
  SetupTop,
} from "./SetupPane";

const meta: Meta<typeof SetupPane> = {
  title: "Tools/Set-up Pane",
  component: SetupPane,
};
export default meta;
type Story = StoryObj<typeof SetupPane>;

const greetings: Greeting[] = [
  { word: "Hallo", size: 44, place: { left: "7%", top: "12%" } },
  { word: "Bonjour", size: 36, place: { right: "6%", top: "8%" } },
  { word: "Hola", size: 34, place: { left: "4%", bottom: "14%" } },
  { word: "Merhaba", size: 42, place: { right: "5%", bottom: "10%" } },
  { word: "Ciao", size: 28, place: { left: "24%", top: "3%" } },
  { word: "Hej", size: 28, place: { right: "30%", bottom: "4%" } },
];

// Stand-in for a slice of a screen: the backdrop in a frame.
function Slice({
  width,
  height,
  children,
}: {
  width: number;
  height?: number;
  children: ReactNode;
}) {
  return (
    <Backdrop
      className="relative max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid"
      style={{ width, height }}
    >
      {children}
    </Backdrop>
  );
}

// Stand-in for the assistant's whole figure, which the figure view draws.
// The head and the body take the person's accent.
function StandInFigure({ size }: { size: number }) {
  return (
    <span className="accent-aurora inline-flex flex-none flex-col items-center">
      <span
        className="relative z-[1] block flex-none"
        style={{
          // As the page draws it: the head keeps its own 64, the body follows the size.
          width: 64,
          height: 64,
          borderRadius: "42% 42% 46% 46% / 48% 48% 44% 44%",
          background: "linear-gradient(160deg, var(--accent-2), var(--accent))",
          boxShadow: `0 0 ${64 * 0.4}px -6px var(--accent), inset 0 ${64 * -0.08}px ${64 * 0.16}px rgba(0,0,0,.18)`,
        }}
      >
        <span className="absolute top-[40%] left-[30%] h-[16%] w-[10%] rounded-full bg-[#fff]" />
        <span className="absolute top-[40%] right-[30%] h-[16%] w-[10%] rounded-full bg-[#fff]" />
      </span>
      <span
        className="block"
        style={{
          width: size * 0.78,
          height: size * 0.9,
          marginTop: size * -0.08,
          borderRadius: "40% 40% 28% 28% / 34% 34% 20% 20%",
          background:
            "linear-gradient(180deg, var(--accent), color-mix(in srgb, var(--accent) 70%, var(--bg)))",
        }}
      />
    </span>
  );
}

function Language() {
  return <ChoiceChip icon={<Globe />}>English &middot; change</ChoiceChip>;
}

function Welcome({
  figureSize,
  withLanguage = true,
  withGreetings = false,
}: {
  figureSize: number;
  withLanguage?: boolean;
  withGreetings?: boolean;
}) {
  return (
    <SetupPane
      stepCount={5}
      step={0}
      figure={<StandInFigure size={figureSize} />}
      hello="Hello"
      lead="I am your home's assistant. Let us begin."
      language={withLanguage ? <Language /> : undefined}
      continueLabel="Get started"
      greetings={withGreetings ? greetings : undefined}
    />
  );
}

export const TheWelcome: Story = {
  name: "The welcome",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Wide">
        <Slice width={1000} height={620}>
          <Welcome figureSize={120} withGreetings />
        </Slice>
      </Cell>
      <Cell caption="Phone width">
        <Slice width={380} height={640}>
          <Welcome figureSize={120} withGreetings />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

function MailAccount({
  waiting = false,
  onBack,
}: {
  waiting?: boolean;
  onBack?: () => void;
}) {
  return (
    <SetupPane
      stepCount={5}
      step={1}
      onBack={onBack ?? (() => {})}
      symbol={<Envelope />}
      title="Mail account"
      lead="Heem sends sign-in codes from this account."
      alternative={<Link>Why is this needed?</Link>}
      continueWaiting={waiting}
    >
      <SetupFields>
        <Field label="Mail server" defaultValue="mail.example.org" />
        <Field label="Port" defaultValue="587" />
        <Field
          label="User name"
          defaultValue="home@example.org"
          className="col-span-full"
        />
        <Field
          label="Password"
          type="password"
          icon={<LockSimple />}
          defaultValue="password"
          className="col-span-full"
        />
      </SetupFields>
    </SetupPane>
  );
}

export const AStepWithFields: Story = {
  name: "A step with fields",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Step 2, with fields">
        <Slice width={440} height={640}>
          <MailAccount />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

function Device({
  step = 2,
  initial = "personal",
}: {
  step?: number;
  initial?: string;
}) {
  const [value, setValue] = useState(initial);
  return (
    <SetupPane
      stepCount={5}
      step={step}
      onBack={() => {}}
      symbol={<Users />}
      title="Whose device is this?"
      lead="You can change this later."
      alternative={<Link>Not sure?</Link>}
    >
      <SetupChoices
        label="Whose device is this?"
        value={value}
        onValueChange={setValue}
      >
        <SetupChoice
          value="personal"
          title="Personal"
          description="My phone. My notifications and assistants."
        />
        <SetupChoice
          value="household"
          title="Household"
          description="Shared by the family. Anyone can use it."
        />
      </SetupChoices>
    </SetupPane>
  );
}

export const AStepWithChoices: Story = {
  name: "A step with choices",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Step 3, one chosen">
        <Slice width={440} height={640}>
          <Device />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

type CodeState = "typing" | "wrong" | "run-out" | "checking";

// The code step with its own state: Continue is off until all six boxes are filled.
function CodeStep({
  initial = "",
  state = "typing",
  focus = false,
}: {
  initial?: string;
  state?: CodeState;
  focus?: boolean;
}) {
  const [code, setCode] = useState(initial);
  const message =
    state === "wrong"
      ? "That code is not right. Try again."
      : state === "run-out"
        ? "That code has run out."
        : undefined;
  const pane = (
    <SetupPane
      stepCount={5}
      step={3}
      onBack={() => {}}
      symbol={<Envelope />}
      title="Enter your code"
      lead="We sent a code to sam@home.example."
      alternative={
        <Link>
          {state === "run-out"
            ? "Ask an admin for a new code"
            : "I have no code"}
        </Link>
      }
      continueOff={code.length < 6}
      continueWaiting={state === "checking"}
    >
      <Code
        className="items-center gap-2"
        autoFocus={focus}
        value={code}
        onValueChange={setCode}
        error={state === "wrong" || state === "run-out"}
        message={message}
        waiting={state === "checking"}
      />
    </SetupPane>
  );
  return pane;
}

export const TheCodeStep: Story = {
  name: "The code step",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Empty: the first box has the focus">
        <Slice width={440} height={640}>
          <CodeStep focus />
        </Slice>
      </Cell>
      <Cell caption="Filled: Continue is on">
        <Slice width={440} height={640}>
          <CodeStep initial="481926" />
        </Slice>
      </Cell>
      <Cell caption="Wrong">
        <Slice width={440} height={640}>
          <CodeStep initial="481927" state="wrong" />
        </Slice>
      </Cell>
      <Cell caption="Run out">
        <Slice width={440} height={640}>
          <CodeStep initial="481926" state="run-out" />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const TheFirstStepHasNoBackWaitingAfterContinue: Story = {
  name: "The first step has no Back; waiting after Continue",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="First step: no Back">
        <Slice width={440}>
          <SetupScreen className="min-h-[0]!">
            <SetupTop stepCount={5} step={0} />
          </SetupScreen>
        </Slice>
      </Cell>
      <Cell caption="Later steps: Back">
        <Slice width={440}>
          <SetupScreen className="min-h-[0]!">
            <SetupTop stepCount={5} step={2} onBack={() => {}} />
          </SetupScreen>
        </Slice>
      </Cell>
      <Cell caption="Waiting after Continue">
        <Slice width={440} height={640}>
          <MailAccount waiting />
        </Slice>
      </Cell>
      <Cell caption="Checking the code">
        <Slice width={440} height={640}>
          <CodeStep initial="481926" state="checking" />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const NarrowAndWide: Story = {
  name: "Narrow and wide",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Phone width, 360">
        <Slice width={360} height={700}>
          <CodeStep initial="481926" />
        </Slice>
      </Cell>
      <Cell caption="Phone width, fields">
        <Slice width={360} height={700}>
          <MailAccount />
        </Slice>
      </Cell>
      <Cell caption="Wide: the pane keeps its 384">
        <Slice width={1000} height={640}>
          <Device />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const GlassPaneWithContinueInside: Story = {
  name: "Glass pane with Continue inside",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Glass, Continue inside">
        <Slice width={440} height={640}>
          <Device step={1} />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const LanguagesOnTheHouseholdTabletsWelcome: Story = {
  name: "Languages on the household tablet's welcome",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="With the language chip">
        <Slice width={440} height={640}>
          <Welcome figureSize={96} />
        </Slice>
      </Cell>
      <Cell caption="As the tablet mockup: none">
        <Slice width={440} height={640}>
          <Welcome figureSize={96} withLanguage={false} />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

// Light, dark and density come from the toolbar; the page draws these two
// cells on the compact sizes.
export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Compact: fields">
        <Slice width={460} height={600}>
          <MailAccount />
        </Slice>
      </Cell>
      <Cell caption="Compact: welcome">
        <Slice width={460} height={600}>
          <Welcome figureSize={96} />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur">
        <Slice width={440} height={640}>
          <SetupPane
            stepCount={5}
            step={3}
            onBack={() => {}}
            symbol={<Envelope />}
            title="Enter your code"
            lead="We sent a code to sam@home.example."
            alternative={<Link>I have no code</Link>}
            fallback="no-blur"
          >
            <Code className="items-center gap-2" defaultValue="481926" />
          </SetupPane>
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};
