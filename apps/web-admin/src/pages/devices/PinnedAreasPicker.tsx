import { ListChecks, Plus, X } from "@heem/assets/icons";
import { listSlotKey, screenAreas } from "@heem/screens";
import {
  FieldMessage,
  Icon,
  List,
  RoundButton,
  Row,
  SettingsField,
  Surface,
} from "@heem/ui";

/** A list of the household, as it can be pinned. */
export type PinnableList = { listId: string; listName: string };

/** A place with nothing picked. */
export const EMPTY_PLACE = "";

/**
 * The four areas on the bar of a household device: "Its four" by place, and
 * "Pick from" with the rest. Taking one away leaves its place empty, and the
 * next one picked goes there.
 */
export function PinnedAreasPicker(props: {
  title: string;
  changed: boolean;
  /** The four keys by place; `EMPTY_PLACE` where nothing is picked. */
  keys: string[];
  /** Undefined: they could not be read, so none is offered and none called gone. */
  lists: PinnableList[] | undefined;
  onKeysChange: (keys: string[]) => void;
}) {
  const { title, changed, keys, lists, onKeysChange } = props;
  const choices = [
    ...screenAreas,
    ...(lists ?? []).map((one) => ({
      key: listSlotKey(one.listId),
      label: one.listName,
      icon: ListChecks,
    })),
  ];
  const emptyAt = keys.indexOf(EMPTY_PLACE);
  const place = (at: number, key: string) =>
    onKeysChange(keys.map((one, index) => (index === at ? key : one)));
  const rest = choices.filter((one) => !keys.includes(one.key));
  return (
    <SettingsField label={title} changed={changed}>
      <div className="grid grid-cols-1 gap-4 @min-[520px]:grid-cols-2">
        <div className="flex min-w-[0] flex-col gap-1">
          <span className="type-label text-text-2">Its four</span>
          <Surface>
            <List role="list" aria-label="Its four">
              {keys.map((key, at) => {
                const choice = choices.find((one) => one.key === key);
                const label =
                  key === EMPTY_PLACE
                    ? "Nothing picked"
                    : (choice?.label ??
                      (lists ? "A list that is gone" : "A list"));
                return (
                  <Row
                    // The place is what the row is.
                    key={at}
                    role="listitem"
                    dimmed={key === EMPTY_PLACE}
                    leading={
                      <span className="flex items-center gap-3">
                        <span className="type-body w-3 text-text-2">
                          {at + 1}
                        </span>
                        {choice ? <Icon icon={choice.icon} /> : null}
                      </span>
                    }
                    title={label}
                    end={
                      key === EMPTY_PLACE ? null : (
                        <RoundButton
                          size="small"
                          aria-label={`Take ${label} off the bar`}
                          icon={<Icon icon={X} small />}
                          onClick={() => place(at, EMPTY_PLACE)}
                        />
                      )
                    }
                  />
                );
              })}
            </List>
          </Surface>
          {emptyAt >= 0 ? (
            <FieldMessage>{`Pick one for place ${emptyAt + 1}.`}</FieldMessage>
          ) : null}
        </div>
        <div className="flex min-w-[0] flex-col gap-1">
          <span className="type-label text-text-2">Pick from</span>
          <Surface>
            <List role="list" aria-label="Pick from">
              {rest.map((one) => (
                <Row
                  key={one.key}
                  role="listitem"
                  leading={<Icon icon={one.icon} />}
                  title={one.label}
                  end={
                    <RoundButton
                      size="small"
                      aria-label={`Put ${one.label} on the bar`}
                      disabled={emptyAt < 0}
                      icon={<Icon icon={Plus} small />}
                      onClick={() => place(emptyAt, one.key)}
                    />
                  }
                />
              ))}
            </List>
          </Surface>
          {lists ? null : (
            <FieldMessage>
              The household's lists could not be read.
            </FieldMessage>
          )}
        </div>
      </div>
    </SettingsField>
  );
}
