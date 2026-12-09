import { CaretDown } from "@heem/assets/icons";
import {
  Avatar,
  Icon,
  MenuButton,
  MenuHeading,
  MenuItem,
  type MenuTriggerProps,
} from "@heem/ui";

/** One assistant of the home, for the menu of assistants. */
export type AssistantChoice = {
  assistantId: string;
  name: string;
};

export type AssistantNameMenuProps = {
  assistants: AssistantChoice[];
  /** The assistant shown: it gets the tick. */
  assistantId: string;
  assistantName: string;
  onChooseAssistant?: (assistantId: string) => void;
  className?: string;
};

/**
 * The assistant's name. With several assistants it carries a caret and opens
 * a menu of them, a tick on the one shown. With one it is only the name.
 */
export function AssistantNameMenu({
  assistants,
  assistantId,
  assistantName,
  onChooseAssistant,
  className,
}: AssistantNameMenuProps) {
  if (assistants.length < 2) {
    return <span className={className}>{assistantName}</span>;
  }
  return (
    <MenuButton
      label="Assistants"
      className="min-w-[0] max-w-full"
      trigger={(props: MenuTriggerProps) => (
        <button
          type="button"
          {...props}
          className={`inline-flex min-w-[0] cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-inherit [font:inherit] outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent ${className ?? ""}`}
        >
          <span className="truncate">{assistantName}</span>
          <Icon icon={CaretDown} small />
        </button>
      )}
    >
      <MenuHeading>Talk to</MenuHeading>
      {assistants.map((assistant) => (
        <MenuItem
          key={assistant.assistantId}
          icon={<Avatar size={24}>{assistant.name.slice(0, 1)}</Avatar>}
          chosen={assistant.assistantId === assistantId}
          onSelect={() => onChooseAssistant?.(assistant.assistantId)}
        >
          {assistant.name}
        </MenuItem>
      ))}
    </MenuButton>
  );
}
