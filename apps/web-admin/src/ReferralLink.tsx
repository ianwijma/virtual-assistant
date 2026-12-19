import { Link } from "@heem/ui";
import type { ReactNode } from "react";

/** A link to another site that opens in a new tab, with the words "Referral link" after it. */
export function ReferralLink(props: { href: string; children: ReactNode }) {
  return (
    <span className="inline-flex flex-wrap items-center gap-2">
      <Link href={props.href} target="_blank" rel="noopener noreferrer">
        {props.children}
      </Link>
      <span className="type-label text-text-3">Referral link</span>
    </span>
  );
}
