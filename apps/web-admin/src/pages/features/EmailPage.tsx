import { Field, Select, SettingsGroup, SettingsLine } from "@heem/ui";
import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { EmailSettings, FeaturesInterface } from "./features";
import { useDraft } from "./useDraft";

const KEEP_OPTIONS = [
  { value: "1", label: "One day" },
  { value: "7", label: "One week" },
  { value: "30", label: "One month" },
  { value: "90", label: "Three months" },
];

/** The mail account for sign-in codes, and how long new emails are kept. */
export function EmailView({ draft, onChange }: ViewProps<EmailSettings>) {
  return (
    <>
      <SettingsGroup
        heading="Household account"
        sentence="This account sends the sign-in codes."
      >
        <SettingsLine>
          <Field
            label="Address"
            readOnly
            copyable
            value={draft.accountAddress}
          />
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup heading="Keeping emails">
        <SettingsLine>
          <Select
            label="Keep new emails for household accounts"
            options={KEEP_OPTIONS}
            value={String(draft.keepNewEmailsDays)}
            onValueChange={(value) =>
              onChange({ ...draft, keepNewEmailsDays: Number(value) })
            }
          />
        </SettingsLine>
      </SettingsGroup>
    </>
  );
}

export function EmailPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadEmail, features.saveEmail);
  return (
    <FeaturePage
      path={["Email"]}
      title="Email"
      sentence="The household mail account."
      state={state}
    >
      {(draft, onChange) => <EmailView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
