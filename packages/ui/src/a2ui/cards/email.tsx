import { useCardHost } from "./CardHost";
import type { ViewProps } from "./drawing";

/**
 * `EmailCard(email_id)`. The assistant gives only the id: the app around the
 * card asks for the email and draws it.
 */
export function EmailCardView({ props }: ViewProps<{ email_id?: string }>) {
  const { emailCard } = useCardHost();
  return props.email_id ? emailCard?.(props.email_id) : null;
}
