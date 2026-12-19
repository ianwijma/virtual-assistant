import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import { SettingsGroup } from "../composed/frames/settings-group/SettingsGroup";
import { EmptyLine } from "../core/label/Label";
import { BackLink, Link } from "../core/link/Link";
import { Row, RowChevron, RowValue } from "../core/row/Row";
import { cx } from "../core/shared/hooks";
import { Glass, Surface } from "../core/surface/Surface";
import {
  entriesOfGroup,
  type LicenceEntry,
  type LicenceList,
  licenceEntryGroups,
  licenceGroupHeadings,
  licenceLabel,
  modelKindLabel,
  textsOfEntry,
} from "./licences";

export type LicencesScreenProps = {
  /** The generated list. `null` when this build does not hold it. */
  licenceList: LicenceList | null;
  /** Opens with this entry (its place in `licence_entries`), for the stories. */
  initialOpenEntry?: number;
  /** Goes on the root. Give it the height of its place; only the body scrolls. */
  className?: string;
};

const header =
  "flex flex-none items-center gap-3 border-0 border-b border-solid border-line px-pad py-3";

/** The line under an entry's name: version, licence and publisher. */
function entryFacts(entry: LicenceEntry): string {
  return [
    entry.model_kind ? modelKindLabel(entry.model_kind) : null,
    entry.entry_version,
    licenceLabel(entry.licence_name),
    `by ${entry.publisher_name}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

function LicenceBox({ children }: { children: string }) {
  return (
    <Surface level={2} className="min-w-[0] p-3">
      <pre className="m-[0] type-mono whitespace-pre-wrap text-text [overflow-wrap:anywhere]">
        {children}
      </pre>
    </Surface>
  );
}

function EntryPage({
  list,
  entry,
  headingRef,
}: {
  list: LicenceList;
  entry: LicenceEntry;
  headingRef: RefObject<HTMLHeadingElement | null>;
}) {
  const texts = textsOfEntry(list, entry);
  return (
    <div className="flex min-w-[0] flex-col gap-3 px-pad py-4">
      <div className="flex flex-col gap-1">
        <h2
          ref={headingRef}
          tabIndex={-1}
          className="m-[0] type-title text-text outline-none [overflow-wrap:anywhere]"
        >
          {entry.entry_name}
        </h2>
        <p className="m-[0] type-label text-text-2">{entryFacts(entry)}</p>
        {entry.source_link ? (
          <Link
            href={entry.source_link}
            target="_blank"
            rel="noreferrer"
            className="w-fit max-w-full overflow-hidden pb-1 text-ellipsis"
          >
            {entry.source_link.replace(/^https?:\/\//, "")}
          </Link>
        ) : null}
      </div>
      {entry.copyright_lines.length > 0 ? (
        <LicenceBox>{entry.copyright_lines.join("\n")}</LicenceBox>
      ) : null}
      {texts.map((text) => (
        <LicenceBox key={text.licence_text_key}>{text.full_text}</LicenceBox>
      ))}
    </div>
  );
}

/**
 * The Licences screen of About: one list grouped by kind, a row for each
 * entry with its name, version and licence. A row opens a second panel with
 * the copyright lines and the full licence text; the back link returns.
 */
export function LicencesScreen({
  licenceList,
  initialOpenEntry,
  className,
}: LicencesScreenProps) {
  const [openEntry, setOpenEntry] = useState<number | null>(
    initialOpenEntry ?? null,
  );
  const body = useRef<HTMLDivElement>(null);
  const entryHeading = useRef<HTMLHeadingElement>(null);
  const listScroll = useRef(0);
  const shownEntry = useRef(openEntry);

  function open(index: number) {
    // The list stays mounted but hidden; its scroll position is lost with the display.
    listScroll.current = body.current?.scrollTop ?? 0;
    setOpenEntry(index);
  }

  // A panel opens at its top, with the focus on its heading. Back returns to the
  // scroll position of the list and the focus on the row that was opened.
  useLayoutEffect(() => {
    const previous = shownEntry.current;
    if (previous === openEntry) return;
    shownEntry.current = openEntry;
    if (!body.current) return;
    if (openEntry !== null) {
      body.current.scrollTop = 0;
      entryHeading.current?.focus();
    } else {
      body.current.scrollTop = listScroll.current;
      body.current
        .querySelector<HTMLElement>(`[data-licence-entry="${previous}"] button`)
        ?.focus({ preventScroll: true });
    }
  }, [openEntry]);

  const entry =
    licenceList && openEntry !== null
      ? licenceList.licence_entries[openEntry]
      : undefined;

  return (
    <Glass className={cx("flex min-w-[0] flex-col overflow-hidden", className)}>
      {licenceList && entry ? (
        <div className={cx(header, "justify-between")}>
          <BackLink onClick={() => setOpenEntry(null)} className="flex-1">
            Licences
          </BackLink>
          <span className="type-body-strong min-w-[0] overflow-hidden text-ellipsis whitespace-nowrap">
            {entry.entry_name}
          </span>
          {/* As wide as the back link, so the title stays in the middle. */}
          <span aria-hidden="true" className="flex-1" />
        </div>
      ) : (
        <div className={header}>
          <h1 className="m-[0] type-heading text-text">Licences</h1>
        </div>
      )}
      <div
        ref={body}
        className="min-h-[0] flex-1 overflow-auto [scrollbar-width:thin]"
      >
        {!licenceList ? (
          <EmptyLine className="p-pad">
            The licence list is not part of this build.
          </EmptyLine>
        ) : (
          <>
            {entry ? (
              <EntryPage
                list={licenceList}
                entry={entry}
                headingRef={entryHeading}
              />
            ) : null}
            {/* The long list stays mounted while an entry is open, so Back does not rebuild its rows. */}
            <div hidden={entry !== undefined}>
              <div className="mx-auto flex w-full max-w-[720px] flex-col gap-3 px-pad py-3">
                {licenceEntryGroups.map((group) => {
                  const entries = entriesOfGroup(licenceList, group);
                  if (entries.length === 0) return null;
                  return (
                    <SettingsGroup
                      key={group}
                      heading={
                        <h2 className="m-[0] [font:inherit] [letter-spacing:inherit] [text-transform:inherit]">
                          {licenceGroupHeadings[group]}
                        </h2>
                      }
                      onGlass
                    >
                      {entries.map((item) => {
                        const index = licenceList.licence_entries.indexOf(item);
                        return (
                          <Row
                            key={index}
                            data-licence-entry={index}
                            title={item.entry_name}
                            description={item.entry_version ?? undefined}
                            end={
                              <>
                                <RowValue>
                                  {licenceLabel(item.licence_name)}
                                </RowValue>
                                <RowChevron />
                              </>
                            }
                            onClick={() => open(index)}
                          />
                        );
                      })}
                    </SettingsGroup>
                  );
                })}
              </div>
            </div>
          </>
        )}
      </div>
    </Glass>
  );
}
