import {
  Banner,
  Button,
  Field,
  Link,
  List,
  Row,
  Select,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  LiveInformation,
  LiveInformationKind,
  Town,
} from "./features";
import { useDraft } from "./useDraft";

const WEATHER_OPTIONS = [
  { value: "none", label: "No weather" },
  { value: "openweather", label: "OpenWeather" },
  { value: "met_norway", label: "MET Norway" },
];

/** How long typing rests before the towns are asked for. */
const TYPING_REST_MS = 250;

const OPENWEATHER_KEYS = "https://home.openweathermap.org/api_keys";
const MET_NORWAY_TERMS = "https://api.met.no/doc/TermsOfService";
const GEONAMES = "https://www.geonames.org";

export function OutsideLink(props: { href: string; children: string }) {
  return (
    <Link href={props.href} target="_blank" rel="noopener noreferrer">
      {props.children}
    </Link>
  );
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** Tries what is stored, and says how it went. */
export function TestLine(props: {
  label: string;
  /** Something is not saved: the test would try the old settings. */
  unsaved: boolean;
  onTest: () => Promise<{ works: boolean; line: string }>;
}) {
  const [waiting, setWaiting] = useState(false);
  const [outcome, setOutcome] = useState<{ works: boolean; line: string }>();
  const test = async () => {
    setWaiting(true);
    setOutcome(undefined);
    try {
      setOutcome(await props.onTest());
    } catch (error) {
      setOutcome({ works: false, line: messageOf(error) });
    } finally {
      setWaiting(false);
    }
  };
  return (
    <SettingsLine>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          size="small"
          disabled={props.unsaved}
          waiting={waiting}
          onClick={() => void test()}
        >
          {props.label}
        </Button>
        {props.unsaved ? (
          <span className="type-label text-text-2">Save first.</span>
        ) : null}
      </div>
      {outcome && !props.unsaved ? (
        <Banner kind={outcome.works ? undefined : "error"}>
          {outcome.works ? `It works. ${outcome.line}` : outcome.line}
        </Banner>
      ) : null}
    </SettingsLine>
  );
}

/** The household's town: what it is, and finding another one. */
function TownGroup(props: {
  town: Town | null;
  changed: boolean;
  findTowns: (nameStart: string) => Promise<Town[]>;
  onChoose: (town: Town | null) => void;
}) {
  const { town, findTowns, onChoose } = props;
  const [typed, setTyped] = useState("");
  const [found, setFound] = useState<Town[]>();
  const [problem, setProblem] = useState("");
  useEffect(() => {
    setProblem("");
    if (typed.trim().length < 2) {
      setFound(undefined);
      return;
    }
    let newest = true;
    const rest = setTimeout(() => {
      findTowns(typed.trim()).then(
        (towns) => {
          if (newest) setFound(towns);
        },
        (error: unknown) => {
          if (newest) setProblem(messageOf(error));
        },
      );
    }, TYPING_REST_MS);
    return () => {
      newest = false;
      clearTimeout(rest);
    };
  }, [typed, findTowns]);
  return (
    <SettingsGroup
      heading="Your town"
      sentence="For the weather at home. Only the place of the town is sent, never your address."
    >
      {town ? (
        <List kind="inset">
          <Row
            title={town.townName}
            description={town.place}
            end={
              <Button kind="quiet" size="small" onClick={() => onChoose(null)}>
                Remove
              </Button>
            }
          />
        </List>
      ) : null}
      <SettingsLine>
        <Field
          label={town ? "Choose another town" : "Find your town"}
          autoComplete="off"
          changed={props.changed}
          clearable
          value={typed}
          message={problem || undefined}
          hint={
            <>
              Too many with one name? Add the letters of the country:
              “Springfield, AU”. A small village may be missing: choose the
              nearest town. The list is from{" "}
              <OutsideLink href={GEONAMES}>GeoNames</OutsideLink>.
            </>
          }
          onValueChange={setTyped}
        />
        {found?.length === 0 ? (
          <span className="type-body text-text-2">No town found.</span>
        ) : null}
      </SettingsLine>
      {found && found.length > 0 ? (
        <List kind="inset" aria-label="Towns found">
          {found.map((one) => (
            <Row
              key={one.townId}
              title={one.townName}
              description={one.place}
              end={
                <Button
                  size="small"
                  aria-label={`Choose ${one.townName}, ${one.place}`}
                  onClick={() => {
                    onChoose(one);
                    setTyped("");
                  }}
                >
                  Choose
                </Button>
              }
            />
          ))}
        </List>
      ) : null}
    </SettingsGroup>
  );
}

/** Where the web search and the weather come from. */
export function LiveInformationView({
  draft,
  onChange,
  saved,
  unsaved,
  keyLost,
  findTowns,
  onTest,
}: ViewProps<LiveInformation> & {
  saved: LiveInformation;
  unsaved: boolean;
  /** A key was typed before the browser loaded the page again. */
  keyLost?: boolean;
  findTowns: (nameStart: string) => Promise<Town[]>;
  onTest: (
    kind: LiveInformationKind,
  ) => Promise<{ works: boolean; line: string }>;
}) {
  const set = (change: Partial<LiveInformation>) =>
    onChange({ ...draft, ...change });
  const changed = (field: keyof LiveInformation) =>
    JSON.stringify(draft[field]) !== JSON.stringify(saved[field]);
  return (
    <>
      <SettingsGroup
        heading="Web search"
        sentence="Assistants search with your own SearXNG server. Only the search words are sent, never who asks."
      >
        <SettingsLine>
          <Field
            label="Address of SearXNG"
            type="url"
            autoComplete="off"
            placeholder="https://search.home.example"
            hint="Its settings must allow JSON answers. Empty: no web search."
            changed={changed("searchAddress")}
            value={draft.searchAddress}
            onValueChange={(searchAddress) => set({ searchAddress })}
          />
          <Field
            label="Most searches a day"
            inputMode="numeric"
            autoComplete="off"
            placeholder="No limit"
            hint={`For everyone together. Today: ${draft.searchesToday}.`}
            changed={changed("searchesPerDay")}
            value={draft.searchesPerDay}
            onValueChange={(searchesPerDay) => set({ searchesPerDay })}
          />
        </SettingsLine>
        {saved.searchAddress ? (
          <TestLine
            label="Test the search"
            unsaved={unsaved}
            onTest={() => onTest("web_search")}
          />
        ) : null}
      </SettingsGroup>
      <SettingsGroup heading="Weather">
        <SettingsLine>
          <Select
            label="Weather service"
            options={WEATHER_OPTIONS}
            changed={changed("weatherService")}
            value={draft.weatherService}
            onValueChange={(service) =>
              set({
                weatherService: service as LiveInformation["weatherService"],
              })
            }
          />
          {draft.weatherService === "openweather" ? (
            <Field
              label="OpenWeather key"
              type="password"
              autoComplete="off"
              placeholder={draft.hasOpenweatherKey ? "A key is stored" : ""}
              hint={
                <>
                  Make one at{" "}
                  <OutsideLink href={OPENWEATHER_KEYS}>OpenWeather</OutsideLink>
                  . It stays on your server, and nobody sees it again.
                </>
              }
              message={keyLost ? "Enter the API key again." : undefined}
              changed={changed("newOpenweatherKey")}
              value={draft.newOpenweatherKey}
              onValueChange={(newOpenweatherKey) => set({ newOpenweatherKey })}
            />
          ) : null}
          {draft.weatherService === "met_norway" ? (
            <Field
              label="Name and contact"
              autoComplete="off"
              placeholder="our-home name@example.com"
              hint={
                <>
                  MET Norway gets this with every request, as you type it. Read{" "}
                  <OutsideLink href={MET_NORWAY_TERMS}>its terms</OutsideLink>{" "}
                  first: by using it you accept them.
                </>
              }
              changed={changed("metNorwayContact")}
              value={draft.metNorwayContact}
              onValueChange={(metNorwayContact) => set({ metNorwayContact })}
            />
          ) : null}
        </SettingsLine>
        {saved.weatherService !== "none" ? (
          <TestLine
            label="Test the weather"
            unsaved={unsaved}
            onTest={() => onTest("weather")}
          />
        ) : null}
      </SettingsGroup>
      <TownGroup
        town={draft.town}
        changed={changed("town")}
        findTowns={findTowns}
        onChoose={(town) => set({ town })}
      />
    </>
  );
}

export function LiveInformationPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadLiveInformation(),
    (draft, saved) => features.saveLiveInformation(draft, saved),
    "",
    "features/live-information",
    // Another admin's change of another field is not taken away.
    true,
  );
  return (
    <FeaturePage
      path={["Live information"]}
      title="Live information"
      sentence="What assistants can look up outside the house: the web and the weather."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <LiveInformationView
          draft={draft}
          onChange={onChange}
          saved={state.saved ?? draft}
          unsaved={state.changeCount > 0}
          keyLost={state.secretLost}
          findTowns={features.findTowns}
          onTest={features.testLiveInformation}
        />
      )}
    </FeaturePage>
  );
}
