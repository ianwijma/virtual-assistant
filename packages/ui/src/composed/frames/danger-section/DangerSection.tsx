import { CaretDown, Check, Clock, Warning } from "@heem/assets/icons";
import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Button } from "../../../core/button/Button";
import { Field, FieldMessage } from "../../../core/field/Field";
import { Icon } from "../../../core/icon/Icon";
import { List, Row } from "../../../core/row/Row";
import { cx, useControlled } from "../../../core/shared/hooks";
import { Surface } from "../../../core/surface/Surface";
import { SettingsGroupHeading } from "../settings-group/SettingsGroup";
import { confirmationKey, shownTyped, type TypedClaim } from "./typed-claim";
import { checkDangerWord } from "./word";

export type DangerActionStatus = "working" | "done";

export type DangerAction = {
  /** Names the action, for the keys and for what is open. */
  id: string;
  /** The icon before the title, such as `<Icon icon={ArrowCounterClockwise} />`. */
  icon: ReactNode;
  /** The name of the action. It is also the word on the danger button. */
  title: string;
  /** One sentence under the title at rest: what it does. */
  summary: string;
  /** What will happen, in plain words, in the open section. */
  consequence: string;
  /** The word to type to confirm, such as "Reset". */
  word: string;
  /** The line under the buttons while it works. */
  workingLine?: ReactNode;
  /** Why the last try did not work. It shows under the field. */
  errorLine?: string;
  /** What followed, in words, once it has acted. It takes the place of the open section. */
  doneNote?: ReactNode;
  /** `working`: the loader shows and nothing can be changed. `done`: the note shows. */
  status?: DangerActionStatus;
  /** Its row is greyed and stays closed; `summary` should say why. */
  disabled?: boolean;
};

export type DangerSectionProps = {
  /** Default "Dangerous actions". `null` leaves the heading out. */
  heading?: ReactNode;
  /** One sentence under the heading, such as "These cannot be undone.". */
  sentence?: ReactNode;
  /** The actions of this page, in order. */
  actions: readonly DangerAction[];
  /** The id of the open action, or `null` for none. Left out, the section keeps it. */
  openId?: string | null;
  /** The action that is open to begin with, when the section keeps it. */
  defaultOpenId?: string | null;
  onOpenChange?: (openId: string | null) => void;
  /** The words typed in the open section. Left out, the section keeps them. */
  typed?: string;
  /** The words typed to begin with, when the section keeps them. */
  defaultTyped?: string;
  onTypedChange?: (typed: string) => void;
  /** The danger button was pressed with the right word. It acts at once. */
  onConfirm?: (id: string) => void;
  className?: string;
};

type Block =
  | { key: string; rows: DangerAction[] }
  | { key: string; action: DangerAction; kind: "open" | "done" };

const liveButton =
  "bg-danger! text-on-accent! border-transparent! " +
  "hover:bg-[color-mix(in_srgb,var(--danger)_88%,var(--text))]! " +
  "active:bg-[color-mix(in_srgb,var(--danger)_78%,var(--text))]! " +
  "[&>span:last-child]:[border-color:color-mix(in_srgb,var(--on-accent)_35%,transparent)] " +
  "[&>span:last-child]:[border-top-color:var(--on-accent)]";

// The chevron points down: the row grows downwards when it is touched.
function DownChevron() {
  return (
    <span aria-hidden="true" className="flex text-text-3 [&>svg]:size-icon-sm!">
      <CaretDown />
    </span>
  );
}

// A disabled row fades what is in it, not its ground, and does not react to
// a pointer.
const greyed =
  "cursor-default! hover:bg-transparent! active:bg-transparent! " +
  "[&_button]:cursor-default [&>*]:opacity-45 [&_.type-label]:text-text-3!";

// A long action name wraps rather than being cut.
const wrapWords =
  "[&_.type-body-strong]:overflow-visible [&_.type-body-strong]:whitespace-normal " +
  "[&_.type-label]:overflow-visible [&_.type-label]:whitespace-normal";

function OpenSection({
  action,
  typed,
  onTypedChange,
  onKeep,
  onConfirm,
}: {
  action: DangerAction;
  typed: string;
  onTypedChange: (typed: string) => void;
  onKeep: () => void;
  onConfirm: () => void;
}) {
  const fieldId = useId();
  const working = action.status === "working";
  const check = checkDangerWord(typed, action.word);
  const live = check === "right";

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && !working) {
      event.stopPropagation();
      onKeep();
    }
  };

  return (
    <Surface
      role="group"
      aria-label={action.title}
      onKeyDown={onKeyDown}
      className={cx(
        "flex min-w-[0] flex-col gap-3 px-pad pt-4 pb-pad",
        "border-[color-mix(in_srgb,var(--danger)_40%,var(--line))]!",
        "in-[[data-glass]]:[background:var(--glass-solid)]",
      )}
    >
      <div className="flex items-center gap-3 text-danger">
        <span className="flex flex-none text-danger">{action.icon}</span>
        <span className="type-body-strong min-w-[0] [overflow-wrap:anywhere]">
          {action.title}
        </span>
      </div>
      <p className="m-[0] max-w-[56ch] type-body text-text">
        {action.consequence}
      </p>
      <div
        data-danger-field=""
        className="flex max-w-[360px] flex-col gap-1 @max-[420px]:max-w-none"
      >
        <label htmlFor={fieldId} className="type-label block text-text-2">
          Type <b className="[font-weight:600] text-text">{action.word}</b> to
          confirm
        </label>
        <Field
          id={fieldId}
          value={typed}
          onValueChange={onTypedChange}
          disabled={working}
          placeholder="Type it here"
          autoComplete="off"
          spellCheck={false}
          message={
            check === "wrong"
              ? `That is not the word. Type ${action.word}.`
              : undefined
          }
        />
        {/* Not the field's own message: the typed word is not at fault, so
            the field keeps its normal look. */}
        {action.errorLine && check !== "wrong" && !working ? (
          <FieldMessage className="flex items-center gap-2">
            <Icon icon={Warning} small />
            {action.errorLine}
          </FieldMessage>
        ) : null}
      </div>
      {/* A long action name takes a line of its own on a phone. */}
      <div className="flex justify-end gap-2 @max-[420px]:flex-wrap @max-[420px]:[&>*]:grow @max-[420px]:[&>*]:basis-auto">
        <Button disabled={working} onClick={onKeep}>
          Keep
        </Button>
        <Button
          kind="danger"
          disabled={!live && !working}
          waiting={working}
          className={live || working ? liveButton : undefined}
          onClick={onConfirm}
        >
          {action.title}
        </Button>
      </div>
      {working && action.workingLine ? (
        <p className="m-[0] flex items-center gap-2 type-label text-text-2">
          <Icon icon={Clock} small />
          {action.workingLine}
        </p>
      ) : null}
    </Surface>
  );
}

/**
 * The end of a settings page, "Dangerous actions". At rest it is a quiet
 * group of rows with danger-coloured titles and icons. A touch grows a row,
 * in place, into a section that says what will happen and asks for the word
 * to be typed before the danger button works. Only one is open at a time.
 * It acts at once and never goes through the save bar.
 */
export function DangerSection({
  heading = "Dangerous actions",
  sentence,
  actions,
  openId,
  defaultOpenId = null,
  onOpenChange,
  typed,
  defaultTyped = "",
  onTypedChange,
  onConfirm,
  className,
}: DangerSectionProps) {
  const rootRef = useRef<HTMLElement>(null);
  const [open, setOpen] = useControlled<string | null>(
    openId,
    defaultOpenId,
    onOpenChange,
  );
  const [words, setWords] = useControlled<string>(
    typed,
    defaultTyped,
    onTypedChange,
  );
  // Where focus goes after the next change: into the field, or back to the row.
  const focusTarget = useRef<{ field: true } | { row: string } | null>(null);

  // It runs when the open action changes.
  useEffect(() => {
    const target = focusTarget.current;
    const root = rootRef.current;
    if (!target || !root) return;
    const place =
      "row" in target
        ? `[data-danger-row="${CSS.escape(target.row)}"] button`
        : "[data-danger-field] input";
    const found = root.querySelector<HTMLElement>(place);
    // Not there yet: opened before this effect of the first drawing ran. It
    // runs again once the field is drawn.
    if (!found) return;
    focusTarget.current = null;
    found.focus();
  }, [open]);

  const openAction = (id: string) => {
    focusTarget.current = { field: true };
    setOpen(id);
  };
  const keep = (id: string) => {
    focusTarget.current = { row: id };
    setOpen(null);
  };

  // One confirmation is active: the one that works, else the one that is open.
  // While one works the others stay at rest and cannot be opened.
  const working = actions.find((action) => action.status === "working");
  // An open action that becomes disabled closes, and stays closed afterwards.
  const openDisabled =
    !working && actions.some((action) => action.id === open && action.disabled);
  useEffect(() => {
    if (openDisabled) setOpen(null);
  }, [openDisabled, setOpen]);
  const activeId = working ? working.id : openDisabled ? null : open;
  const activeKey = confirmationKey(
    actions.find((action) => action.id === activeId),
  );

  // The words count only for the confirmation they were typed for, here.
  // Whenever it changes (another action, closed, a new word) the claim starts
  // empty, so words left over, or a parent that is late to catch up, never
  // make the danger button work. With `typed` given, a parent that changes
  // what is typed (such as capitals) leaves the field empty.
  const [claim, setClaim] = useState<TypedClaim>(() => ({
    key: activeKey,
    text: words,
  }));
  if (claim.key !== activeKey) setClaim({ key: activeKey, text: "" });
  const shownWords = shownTyped(claim, activeKey, words);
  // The owner of the words hears that nothing carries over.
  const lastKey = useRef(activeKey);
  useEffect(() => {
    if (lastKey.current === activeKey) return;
    lastKey.current = activeKey;
    if (words !== "") setWords("");
  }, [activeKey, words, setWords]);

  const blocks: Block[] = [];
  for (const action of actions) {
    const kind =
      action.status === "done"
        ? "done"
        : action.id === activeId
          ? "open"
          : "row";
    if (kind === "row") {
      const last = blocks.at(-1);
      if (last && "rows" in last) last.rows.push(action);
      else blocks.push({ key: action.id, rows: [action] });
    } else {
      blocks.push({ key: action.id, action, kind });
    }
  }

  return (
    <section
      ref={rootRef}
      className={cx("@container flex w-full min-w-[0] flex-col", className)}
    >
      {heading === null ? null : (
        <SettingsGroupHeading heading={heading} sentence={sentence} />
      )}
      <div className="flex min-w-[0] flex-col gap-2">
        {blocks.map((block) => {
          if ("rows" in block) {
            return (
              <Surface key={block.key} className="w-full overflow-hidden">
                <List>
                  {block.rows.map((action) => (
                    <Row
                      key={action.id}
                      data-danger-row={action.id}
                      danger
                      aria-disabled={
                        working !== undefined || action.disabled
                          ? true
                          : undefined
                      }
                      leading={action.icon}
                      title={action.title}
                      description={action.summary}
                      end={<DownChevron />}
                      aria-expanded={false}
                      className={cx(wrapWords, action.disabled && greyed)}
                      onClick={() => {
                        if (!working && !action.disabled) openAction(action.id);
                      }}
                    />
                  ))}
                </List>
              </Surface>
            );
          }
          if (block.kind === "done") {
            return (
              <Surface
                key={block.key}
                className="flex items-start gap-3 px-pad py-3 type-body text-text in-[[data-glass]]:[background:var(--glass-solid)]"
              >
                <Icon icon={Check} tone="success" className="mt-[2px]" />
                <p className="m-[0] min-w-[0] flex-1">
                  {block.action.doneNote}
                </p>
              </Surface>
            );
          }
          return (
            <OpenSection
              key={block.key}
              action={block.action}
              typed={shownWords}
              onTypedChange={(next) => {
                setClaim({ key: activeKey, text: next });
                setWords(next);
              }}
              onKeep={() => keep(block.action.id)}
              onConfirm={() => onConfirm?.(block.action.id)}
            />
          );
        })}
      </div>
    </section>
  );
}
