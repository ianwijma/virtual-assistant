import type { GoogleCode } from "@heem/bridge";
import { Button } from "@heem/ui";
import { useState } from "react";

/** The word on the button that opens Google's page. */
export const OPEN_GOOGLE = "Open Google";

/** The code to type on Google's page, large enough to read from another device. */
export function GoogleCodeBox({ code }: { code: GoogleCode }) {
  const [isCopied, setIsCopied] = useState(false);
  // A page without https has no clipboard.
  const clipboard = navigator.clipboard as Clipboard | undefined;
  const copy = async () => {
    try {
      await clipboard?.writeText(code.user_code);
      setIsCopied(true);
    } catch {
      // The code can still be selected and typed.
    }
  };
  return (
    <div className="flex flex-col items-center gap-2 rounded-md bg-control p-4">
      <span className="type-label text-text-2">
        {code.verification_url.replace(/^https:\/\/(www\.)?/, "")}
      </span>
      <output className="type-title tracking-[.04em]! select-all">
        {code.user_code}
      </output>
      {clipboard ? (
        <Button size="small" onClick={() => void copy()}>
          {isCopied ? "Copied" : "Copy the code"}
        </Button>
      ) : null}
    </div>
  );
}
