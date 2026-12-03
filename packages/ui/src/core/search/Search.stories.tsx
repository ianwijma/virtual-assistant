import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import {
  Cell,
  Cells,
  FocusOnMount,
  OnGlass,
  OnPlain,
  Wallpaper,
} from "../story/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Highlight, Search, SearchResults } from "./Search";

const meta: Meta<typeof Search> = { title: "Core/Search", component: Search };
export default meta;
type Story = StoryObj<typeof Search>;

function Launcher({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <Cell caption={caption}>
      <Glass thick className="w-[480px]">
        {children}
      </Glass>
    </Cell>
  );
}

function Results({ query }: { query: string }) {
  return (
    <SearchResults>
      <span className="type-body block">
        <Highlight text="Shopping list" query={query} />
      </span>
      <span className="type-body block text-text-2">
        <Highlight text="Add to shopping list…" query={query} />
      </span>
    </SearchResults>
  );
}

export const TheLauncherLine: Story = {
  name: "The launcher line",
  render: () => (
    <Wallpaper className="rounded-xl p-6">
      <div className="flex flex-col gap-4">
        <Launcher caption="Empty, with the caret and a placeholder">
          <FocusOnMount>
            <Search launcher placeholder="Search lists, timers and settings" />
          </FocusOnMount>
        </Launcher>
        <Launcher caption="Typed">
          <Search launcher defaultValue="shopping" />
        </Launcher>
        <Launcher caption="Typed, with results under it">
          <Search launcher defaultValue="shopping" />
          <Results query="shopping" />
        </Launcher>
      </div>
    </Wallpaper>
  ),
};

const fieldWidth = "w-[215px]";

function Field215({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <Cell caption={caption}>
      <div className={fieldWidth}>{children}</div>
    </Cell>
  );
}

// The field carries the pointer states; `data-state` lands on its input.
const fieldStates = {
  pseudo: {
    hover: ['div:has(> input[data-state="hover"])'],
    focusWithin: ['div:has(> input[data-state="focus"])'],
  },
};

export const TheRegularSearchField: Story = {
  name: "The regular search field",
  parameters: fieldStates,
  render: () => (
    <div className="flex flex-col gap-6">
      <OnGlass>
        <Cells>
          <Field215 caption="Empty, with a placeholder">
            <Search placeholder="Search settings" />
          </Field215>
          <Field215 caption="Focus">
            <Search placeholder="Search settings" data-state="focus" />
          </Field215>
          <Field215 caption="Typed">
            <Search
              placeholder="Search settings"
              defaultValue="wake"
              data-state="focus"
            />
          </Field215>
          <Field215 caption="Typed, with Clear">
            <Search
              placeholder="Search settings"
              defaultValue="wake word"
              data-state="focus"
            />
          </Field215>
          <Field215 caption="Pointed at">
            <Search placeholder="Search settings" data-state="hover" />
          </Field215>
          <Field215 caption="Disabled">
            <Search placeholder="Search settings" disabled />
          </Field215>
        </Cells>
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Cells>
            <Field215 caption="Compact, empty">
              <Search placeholder="Search settings" />
            </Field215>
            <Field215 caption="Compact, typed">
              <Search
                placeholder="Search settings"
                defaultValue="wake word"
                data-state="focus"
              />
            </Field215>
          </Cells>
        </OnPlain>
      </div>
    </div>
  ),
};

const matches = [
  { text: "Wake words", where: "Assistants › Juno › Identity" },
  { text: "Wake word sensitivity", where: "Speech" },
  {
    text: "Quiet at night (stops the wake word)",
    where: "Devices › Kitchen tablet › Sound and motion",
  },
];

export const TheMatchedPart: Story = {
  name: "The matched part",
  render: () => (
    <div className="compact">
      <OnPlain>
        <div className="flex w-[420px] flex-col gap-[10px]">
          {matches.map((match) => (
            <div key={match.text} className="flex flex-col">
              <span className="type-body">
                <Highlight text={match.text} query="wake" />
              </span>
              <span className="type-label text-text-2">{match.where}</span>
            </div>
          ))}
        </div>
      </OnPlain>
    </div>
  ),
};

function Working() {
  const [query, setQuery] = useState("");
  const everything = [
    "Wake word",
    "Wake word sensitivity",
    "Quiet at night",
    "Speech model",
    "Language",
  ];
  const found = everything.filter((line) =>
    line.toLowerCase().includes(query.trim().toLowerCase()),
  );
  return (
    <Backdrop className="rounded-xl p-6">
      <Surface className="flex w-[300px] flex-col gap-3 p-4">
        <Search
          placeholder="Search settings"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onClear={() => setQuery("")}
        />
        {found.map((line) => (
          <span key={line} className="type-body">
            <Highlight text={line} query={query} />
          </span>
        ))}
      </Surface>
    </Backdrop>
  );
}

// The search of the side bar: it filters in place as the person types.
export const InUse: Story = {
  name: "In use",
  render: () => <Working />,
};

export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-3">
        <Search placeholder="Search settings" />
        <Search placeholder="Search settings" defaultValue="wake word" />
        <Glass thick>
          <Search launcher defaultValue="shopping" />
          <Results query="shopping" />
        </Glass>
      </div>
    </StoryGrid>
  ),
};
