import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { type ApprovalValue, ApprovalView } from "./ApprovalView";

const text = (value_text: string): ApprovalValue => ({
  value_kind: "text",
  value_text,
});

describe("ApprovalView", () => {
  it("shows who asks, the description, a label and value per row, the tool and the buttons", () => {
    const html = renderToStaticMarkup(
      <ApprovalView
        assistantName="Juno"
        description="Send a notification to a person."
        toolName="notifications.send"
        rows={[
          { label: "To", label_is_exact_name: false, values: [text("Sam")] },
          {
            label: "Text",
            label_is_exact_name: false,
            values: [text("Dinner is at 7.")],
          },
        ]}
      />,
    );
    // The text between the tags, one piece each.
    const pieces = html.replace(/(<[^>]+>)+/g, "|");
    expect(pieces).toContain("|Juno asks|");
    expect(pieces).toContain("|Send a notification to a person.|");
    expect(pieces).toContain("|To|Sam|");
    expect(pieces).toContain("|Text|Dinner is at 7.|");
    expect(pieces).toContain("|notifications.send|");
    expect(pieces).toContain("|Approve|");
    expect(pieces).toContain("|Deny|");
    // Long values are cut after four lines.
    expect(html).toContain("line-clamp-4");
    expect(html).not.toContain("{");
  });

  it("draws an empty value unlike the text Empty, and warns of hidden characters", () => {
    const html = renderToStaticMarkup(
      <ApprovalView
        assistantName="Juno"
        description="Search the clipboard."
        toolName="clipboard.search"
        rows={[
          {
            label: "Query",
            label_is_exact_name: false,
            values: [{ value_kind: "placeholder", value_text: "Empty" }],
          },
          {
            label: "Also",
            label_is_exact_name: false,
            values: [text("Empty"), text("pay​roll")],
          },
          {
            label: "Body",
            label_is_exact_name: false,
            values: [text("می‌روم 👩‍💻")],
          },
        ]}
      />,
    );
    expect(html.match(/data-placeholder/g)).toHaveLength(1);
    // The text looks normal, with one warning line under it.
    expect(html).toContain(">payroll<");
    expect(html).not.toContain("​");
    expect(html.match(/data-hidden-characters/g)).toHaveLength(1);
    expect(html).toContain("This text holds hidden characters.");
    // Ordinary joiners stay, without a warning.
    expect(html).toContain("می‌روم 👩‍💻");
  });

  it("warns of a joiner between digits or beside a space", () => {
    for (const name of ["Tablet ١‌٢", "Tablet 1‍2", "Tablet ‌12", "می‌👩"]) {
      const html = renderToStaticMarkup(
        <ApprovalView
          assistantName="Juno"
          description="Send a notification."
          toolName="notifications.send"
          rows={[
            {
              label: "Device",
              label_is_exact_name: false,
              values: [text(name)],
            },
          ]}
        />,
      );
      expect(html.match(/data-hidden-characters/g)).toHaveLength(1);
    }
  });
});
