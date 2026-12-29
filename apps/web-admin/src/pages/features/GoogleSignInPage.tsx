import { Field, SettingsGroup, SettingsLine } from "@heem/ui";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, GoogleApp } from "./features";
import { OutsideLink, TestLine } from "./LiveInformationPage";
import { useDraft } from "./useDraft";

const NEW_PROJECT = "https://console.cloud.google.com/projectcreate";
const BRANDING = "https://console.cloud.google.com/auth/branding";
const CLIENTS = "https://console.cloud.google.com/auth/clients";

/** The two values from Google, and how to get them. */
export function GoogleSignInView({
  draft,
  onChange,
  saved,
  secretLost,
  onTest,
}: ViewProps<GoogleApp> & {
  saved: GoogleApp;
  /** A secret was typed before the browser loaded the page again. */
  secretLost?: boolean;
  onTest: FeaturesInterface["testGoogleApp"];
}) {
  const isChanged =
    draft.clientId !== saved.clientId || draft.newClientSecret !== "";
  return (
    <>
      {saved.clientId === "" ? (
        <SettingsGroup heading="At Google, once">
          <SettingsLine>
            <ol className="type-body m-[0] flex list-decimal flex-col gap-2 pl-4">
              <li>
                Make a <OutsideLink href={NEW_PROJECT}>new project</OutsideLink>
                , with any name.
              </li>
              <li>
                Fill in its <OutsideLink href={BRANDING}>Branding</OutsideLink>.
                Choose External when Google asks who it is for.
              </li>
              <li>
                Make a <OutsideLink href={CLIENTS}>client</OutsideLink> of the
                type "TVs and Limited Input devices".
              </li>
              <li>Copy its client ID and client secret into the fields.</li>
            </ol>
          </SettingsLine>
        </SettingsGroup>
      ) : null}
      <SettingsGroup
        heading="Your app at Google"
        sentence="Google tells Heem only the address of who signs in. Heem cannot see their mail or files."
      >
        <SettingsLine>
          <Field
            label="Client ID"
            autoComplete="off"
            placeholder="Ends in .apps.googleusercontent.com"
            hint="Empty: nobody signs in with Google."
            changed={draft.clientId !== saved.clientId}
            value={draft.clientId}
            onValueChange={(clientId) => onChange({ ...draft, clientId })}
          />
          <Field
            label="Client secret"
            type="password"
            autoComplete="off"
            placeholder={draft.hasClientSecret ? "A secret is stored" : ""}
            message={secretLost ? "Enter the client secret again." : undefined}
            changed={draft.newClientSecret !== ""}
            value={draft.newClientSecret}
            onValueChange={(newClientSecret) =>
              onChange({ ...draft, newClientSecret })
            }
          />
        </SettingsLine>
        {draft.clientId ? (
          <TestLine
            label="Test the client ID"
            unsaved={isChanged}
            onTest={onTest}
          />
        ) : null}
      </SettingsGroup>
    </>
  );
}

export function GoogleSignInPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft<GoogleApp>(
    features.loadGoogleApp,
    features.saveGoogleApp,
    "",
    "features/google-sign-in",
  );
  return (
    <FeaturePage
      path={["Google sign-in"]}
      title="Google sign-in"
      sentence="People sign in to Heem with their Google account, besides the mailed code."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <GoogleSignInView
          draft={draft}
          onChange={onChange}
          saved={state.saved ?? draft}
          secretLost={state.secretLost}
          onTest={features.testGoogleApp}
        />
      )}
    </FeaturePage>
  );
}
