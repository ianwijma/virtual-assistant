import { Link } from "@heem/ui";
import type { ReactNode } from "react";

/**
 * A link to another site that opens in a new tab. The words "Referral link"
 * stand after it only when the address is a referral address.
 */
export function ReferralLink(props: {
  href: string;
  isReferralAddress: boolean;
  children: ReactNode;
}) {
  return (
    <span className="inline-flex flex-wrap items-center gap-2">
      <Link href={props.href} target="_blank" rel="noopener noreferrer">
        {props.children}
      </Link>
      {props.isReferralAddress ? (
        <span className="type-label text-text-3">Referral link</span>
      ) : null}
    </span>
  );
}
