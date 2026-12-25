import type { CloudVoiceState } from "@heem/bridge";
import { Chip, Field, SettingsGroup, SettingsLine } from "@heem/ui";
import { useState } from "react";
import { ReferralLink } from "../../ReferralLink";
import { ELEVENLABS_LINK } from "../../referralLinks";
import type { SpeechVoice } from "./api";
import { type CloudCompany, companyTitle } from "./cloudVoices";

type Look = {
  chip: string;
  kind: "label" | "success" | "warning" | "danger";
  line: (voiceCount: number) => string;
};

const countOf = (voiceCount: number) =>
  `${voiceCount} ${voiceCount === 1 ? "voice" : "voices"}`;

const LOOKS: Record<CloudVoiceState, Look> = {
  not_set_up: { chip: "Not set up", kind: "label", line: () => "Needs a key" },
  loading: {
    chip: "Checking",
    kind: "label",
    line: () => "Asking for its voices",
  },
  ready: { chip: "Set up", kind: "success", line: countOf },
  key_refused: {
    chip: "Key refused",
    kind: "danger",
    line: () => "Check the key, or paste a new one",
  },
  unreachable: {
    chip: "No answer",
    kind: "warning",
    line: () => "Cannot be reached now",
  },
};

/** One row for each cloud voice company; an opened row takes its key. */
export function CloudVoicesGroup(props: {
  companies: readonly CloudCompany[];
  voices: readonly SpeechVoice[];
  /** The keys typed and not saved, by provider name. */
  keyDrafts: Record<string, string>;
  onKeyDraft: (providerName: string, key: string) => void;
}) {
  const [openedName, setOpenedName] = useState<string | null>(null);
  if (props.companies.length === 0) return null;
  return (
    <SettingsGroup heading="Cloud voices">
      {props.companies.map(({ providerName, state }) => {
        const look = LOOKS[state];
        const isOpened = providerName === openedName;
        const voiceCount = props.voices.filter(
          (one) => one.providerName === providerName,
        ).length;
        return (
          <div key={providerName} className="flex flex-col">
            <button
              type="button"
              aria-expanded={isOpened}
              onClick={() => setOpenedName(isOpened ? null : providerName)}
              className="flex cursor-pointer items-center gap-3 border-0 bg-transparent px-pad py-3 text-left text-text"
            >
              <span className="flex min-w-[0] flex-1 flex-col">
                <span className="type-body">{companyTitle(providerName)}</span>
                <span className="type-label text-text-2">
                  {look.line(voiceCount)}
                </span>
              </span>
              <Chip kind={look.kind} dot>
                {look.chip}
              </Chip>
            </button>
            {isOpened ? (
              <SettingsLine>
                <Field
                  label="Key"
                  type="password"
                  autoComplete="new-password"
                  value={props.keyDrafts[providerName] ?? ""}
                  placeholder={
                    state === "not_set_up"
                      ? "Paste the key"
                      : "A key is kept. Type to replace it."
                  }
                  onValueChange={(key) => props.onKeyDraft(providerName, key)}
                />
                {providerName === "elevenlabs" && state === "not_set_up" ? (
                  <ReferralLink
                    href={ELEVENLABS_LINK.address}
                    isReferralAddress={ELEVENLABS_LINK.isReferralAddress}
                  >
                    Get an ElevenLabs key
                  </ReferralLink>
                ) : null}
              </SettingsLine>
            ) : null}
          </div>
        );
      })}
    </SettingsGroup>
  );
}
