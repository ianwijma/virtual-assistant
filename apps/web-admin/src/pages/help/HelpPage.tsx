import { ArrowRight, CaretDown, CaretRight } from "@heem/assets/icons";
import type { Role } from "@heem/bridge";
import {
  Button,
  Icon,
  PageHead,
  Row,
  Search,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { Fragment, useMemo, useState } from "react";
import { foundTopics, topicsFor } from "./topics";

/**
 * Questions about Heem itself, to search and to open. No AI: these are the texts
 * the assistants answer from.
 */
export function HelpPage(props: {
  role: Role;
  /** Goes to a page of the panel, by its name in the side bar. */
  onOpenPage: (pageName: string) => void;
}) {
  const { role, onOpenPage } = props;
  const topics = useMemo(() => topicsFor(role), [role]);
  const [search, setSearch] = useState("");
  // What a person opened or closed. Until then a search opens its first answer.
  const [chosenKey, setChosenKey] = useState<string | null>();
  const found = foundTopics(topics, search);
  const openKey =
    chosenKey === undefined && search.trim() ? found[0]?.topicKey : chosenKey;

  return (
    <>
      <PageHead
        title="Help"
        sentence="How Heem works, and where a setting is. You can also ask an assistant on your phone, computer or tablet."
      />
      <Search
        aria-label="Search help"
        placeholder="Search help"
        className="flex-none"
        value={search}
        onValueChange={(next) => {
          setSearch(next);
          setChosenKey(undefined);
        }}
      />
      <SettingsGroup heading={search.trim() ? "Found" : "Questions"}>
        {found.map((topic) => {
          const isOpen = topic.topicKey === openKey;
          const { pageName } = topic;
          return (
            <Fragment key={topic.topicKey}>
              <Row
                wrapTitle
                title={topic.question}
                aria-expanded={isOpen}
                end={<Icon icon={isOpen ? CaretDown : CaretRight} small />}
                onClick={() => setChosenKey(isOpen ? null : topic.topicKey)}
              />
              {isOpen ? (
                <SettingsLine>
                  <p className="type-body m-[0]">{topic.answer}</p>
                  {pageName ? (
                    <Button
                      icon={<ArrowRight />}
                      className="self-start"
                      onClick={() => onOpenPage(pageName)}
                    >
                      {`Open ${pageName}`}
                    </Button>
                  ) : null}
                </SettingsLine>
              ) : null}
            </Fragment>
          );
        })}
        {found.length === 0 ? (
          <Row
            wrapDescription
            title="Nothing found"
            description="Try one other word. Or use Report a bug or idea, at the foot of the side bar."
          />
        ) : null}
      </SettingsGroup>
    </>
  );
}
