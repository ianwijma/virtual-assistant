import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ApprovalView } from "./ApprovalView";

describe("ApprovalView", () => {
  it("shows the description, a label and value per row, the tool and the buttons", () => {
    const html = renderToStaticMarkup(
      <ApprovalView
        description="Send a notification to a person."
        toolName="notifications.send"
        rows={[
          { label: "To", value: "Sam" },
          { label: "Text", value: "Dinner is at 7." },
        ]}
      />,
    );
    // The text between the tags, one piece each.
    const text = html.replace(/(<[^>]+>)+/g, "|");
    expect(text).toContain("|Send a notification to a person.|");
    expect(text).toContain("|To|Sam|");
    expect(text).toContain("|Text|Dinner is at 7.|");
    expect(text).toContain("|notifications.send|");
    expect(text).toContain("|Approve|");
    expect(text).toContain("|Deny|");
    // Long values are cut after four lines.
    expect(html).toContain("line-clamp-4");
    expect(html).not.toContain("{");
  });
});
