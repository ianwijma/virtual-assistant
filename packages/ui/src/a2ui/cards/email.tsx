import { useCardHost } from "./CardHost";
import { useCardAround, type ViewProps } from "./drawing";

/**
 * `EmailCard(email_id)`. The assistant gives only the id: the app around the
 * card asks for the email and draws it.
 */
export function EmailCardView({ props }: ViewProps<{ email_id?: string }>) {
  const { emailCard } = useCardHost();
  const { large = false } = useCardAround();
  return props.email_id ? emailCard?.(props.email_id, large) : null;
}
