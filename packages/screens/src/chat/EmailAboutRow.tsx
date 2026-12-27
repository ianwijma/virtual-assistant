import { EnvelopeSimple, X } from "@heem/assets/icons";
import { Button, Icon, List, Row } from "@heem/ui";

/** The email the next words are about, above the chat bar, with its cross. */
export function EmailAboutRow({
  about,
  onDrop,
}: {
  about: { from: string; subject: string };
  onDrop?: () => void;
}) {
  return (
    <List kind="float" className="flex-none">
      <Row
        float
        leading={<Icon icon={EnvelopeSimple} />}
        title={about.from}
        description={about.subject}
        end={
          <Button
            kind="quiet"
            size="small"
            iconOnly
            aria-label="Drop this email"
            onClick={onDrop}
          >
            <Icon icon={X} small />
          </Button>
        }
      />
    </List>
  );
}
