import {
  Field,
  Segmented,
  SettingsField,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  CONVERSATION_MODES,
  type ConversationMode,
  type ConversationSettings,
  type FeaturesInterface,
} from "./features";
import { useDraft } from "./useDraft";

const MODE_WORDS: Record<ConversationMode, string> = {
  assistant_decides:
    "The wake word is needed again, unless the assistant asked a question.",
  continuous:
    "The device listens on. Anyone in the room can speak without the wake word.",
};

/** How conversations go on and end, for every device without its own choice. */
export function ConversationsView({
  draft,
  onChange,
  saved,
}: ViewProps<ConversationSettings> & { saved: ConversationSettings }) {
  return (
    <>
      <SettingsGroup
        heading="Spoken conversations"
        sentence="A device can have its own choice, on its page under Devices. A personal phone or computer is Continuous only when its owner turns that on there. A call always goes on until End."
      >
        <SettingsLine>
          <SettingsField
            label="After an answer"
            changed={draft.mode !== saved.mode}
          >
            <Segmented
              aria-label="After an answer"
              options={CONVERSATION_MODES}
              value={draft.mode}
              onValueChange={(mode) =>
                onChange({ ...draft, mode: mode as ConversationMode })
              }
            />
          </SettingsField>
          <span className="type-label text-text-2">
            {MODE_WORDS[draft.mode]}
          </span>
        </SettingsLine>
        <SettingsLine>
          <Field
            label="Closes after a silence of"
            changed={draft.silenceSeconds !== saved.silenceSeconds}
            type="number"
            unit="seconds"
            min={5}
            max={300}
            value={draft.silenceSeconds}
            onValueChange={(silenceSeconds) =>
              onChange({ ...draft, silenceSeconds })
            }
          />
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup
        heading="Cards"
        sentence="A timer, list or email that somebody asks for shows large in Chat, and then folds into a row. A device can have its own time, on its page under Devices."
      >
        <SettingsLine>
          <Field
            label="Asked-for cards stay large for"
            hint="With 0 a card is never large."
            changed={draft.cardSeconds !== saved.cardSeconds}
            type="number"
            unit="seconds"
            min={0}
            max={300}
            value={draft.cardSeconds}
            onValueChange={(cardSeconds) => onChange({ ...draft, cardSeconds })}
          />
        </SettingsLine>
      </SettingsGroup>
    </>
  );
}

export function ConversationsPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadConversations(),
    (draft) => {
      const seconds = Number(draft.silenceSeconds);
      if (!Number.isInteger(seconds) || seconds < 5 || seconds > 300) {
        throw new Error("The silence must be 5 to 300 whole seconds.");
      }
      const cardSeconds = Number(draft.cardSeconds);
      if (
        draft.cardSeconds.trim() === "" ||
        !Number.isInteger(cardSeconds) ||
        cardSeconds < 0 ||
        cardSeconds > 300
      ) {
        throw new Error("A card stays large for 0 to 300 whole seconds.");
      }
      return features.saveConversations(draft);
    },
    "",
    "features/conversations",
  );
  return (
    <FeaturePage
      path={["Conversations"]}
      title="Conversations"
      sentence="How a conversation with an assistant goes on, and when it ends."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <ConversationsView
          draft={draft}
          onChange={onChange}
          saved={state.saved ?? draft}
        />
      )}
    </FeaturePage>
  );
}
