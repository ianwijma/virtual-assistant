import type { Role } from "@heem/bridge";
// The texts the assistants answer from (`heem.help`), so both say the same.
import listed from "../../../../../crates/modules/src/help_topics.json";

export type ListedTopic = {
  topic_key: string;
  question: string;
  answer: string;
  /** The page of the panel it is about. */
  page_name?: string;
  is_for_admins: boolean;
  /** The answer for somebody who is not an admin, when it is another one. */
  member_answer?: string;
  /** The page of that other answer. */
  member_page_name?: string;
  /**
   * The words of the screens that the answers name, by the place of the screen
   * in the code. A test looks for each of them there.
   */
  named_labels: Record<string, string[]>;
};

// Each topic names other places, so its own type does not fit a record.
export const LISTED_TOPICS = listed as unknown as ListedTopic[];

/** A question about Heem, with the answer for the person who reads it. */
export type HelpTopic = {
  topicKey: string;
  question: string;
  answer: string;
  pageName?: string;
};

/** The questions for a role. The same rules as `heem.help` in help.rs. */
export function topicsFor(role: Role): HelpTopic[] {
  return LISTED_TOPICS.map((topic) => {
    const own = { topicKey: topic.topic_key, question: topic.question };
    if (role === "admin") {
      return { ...own, answer: topic.answer, pageName: topic.page_name };
    }
    if (topic.member_answer !== undefined) {
      return {
        ...own,
        answer: topic.member_answer,
        pageName: topic.member_page_name,
      };
    }
    if (topic.is_for_admins) {
      return {
        ...own,
        answer: `Only an admin of the household can do this. ${topic.answer}`,
      };
    }
    return { ...own, answer: topic.answer, pageName: topic.page_name };
  });
}

/** The questions in which every word of the search is. Those that ask it come first. */
export function foundTopics(topics: HelpTopic[], search: string): HelpTopic[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const holds = (text: string) =>
    words.every((word) => text.toLowerCase().includes(word));
  const inQuestion = topics.filter((topic) => holds(topic.question));
  const elsewhere = topics.filter(
    (topic) =>
      !inQuestion.includes(topic) && holds(`${topic.question} ${topic.answer}`),
  );
  return [...inQuestion, ...elsewhere];
}
