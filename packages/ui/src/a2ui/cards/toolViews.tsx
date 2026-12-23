// The pickers, whose choices the server fills in, and the settings group.

import { Desktop } from "@heem/assets/icons";
import { useId } from "react";
import {
  SettingsGroup,
  SettingsLine,
} from "../../composed/frames/settings-group/SettingsGroup";
import { PersonChoices } from "../../composed/tools/person-picker/PersonPicker";
import type { PickerChoice } from "../../composed/tools/person-picker/person-picker";
import { Icon } from "../../core/icon/Icon";
import { EmptyLine } from "../../core/label/Label";
import { heemContentAttribute } from "../catalog";
import { accentClassOf } from "./accent";
import { buildChildren } from "./BaseContents";
import { GroupLabel } from "./BaseInputs";
import { useCardHost } from "./CardHost";
import {
  InputMessage,
  type InputValues,
  plainText,
  useCardInput,
  type ViewProps,
} from "./drawing";

type ServerChoice = {
  id: string;
  name: string;
  person?: string;
  accent?: unknown;
  has_photo?: boolean;
  guest?: boolean;
};

type PickerValues = Omit<InputValues<string[]>, "value" | "setValue"> & {
  choice?: string[];
  setChoice?: (choice: string[]) => void;
  choices?: ServerChoice[];
  several?: boolean;
};

const noPhotos = () => ({}) as Record<string, string>;

function pickerView(kind: "person" | "device") {
  return function PickerView(view: ViewProps<PickerValues>) {
    const { props } = view;
    const id = useId();
    const usePhotos = useCardHost().usePersonPhotos ?? noPhotos;
    const photos = usePhotos();
    const several = props.several === true;
    const choices: PickerChoice[] = (
      Array.isArray(props.choices) ? props.choices : []
    ).map((choice) => {
      const name = plainText(choice.name);
      return {
        id: choice.id,
        name,
        ...(kind === "device"
          ? { deviceIcon: <Icon icon={Desktop} /> }
          : {
              initial: name.trim().charAt(0).toUpperCase(),
              accentClass: accentClassOf(choice.accent),
              photo: choice.person ? photos[choice.person] : undefined,
              guest: choice.guest,
            }),
      };
    });
    // Only what is among the choices, and one at most where only one may be.
    const chosen = (Array.isArray(props.choice) ? props.choice : [])
      .filter((value) => choices.some((choice) => choice.id === value))
      .slice(0, several ? undefined : 1);
    const input = useCardInput(
      { ...view, props: { ...props, setValue: props.setChoice } },
      "[role=radiogroup], [role=group]",
      chosen,
      "choice",
    );
    const label = plainText(props.label);
    return (
      <div {...input.frame} {...{ [heemContentAttribute]: "" }}>
        <GroupLabel id={id}>{label}</GroupLabel>
        {choices.length === 0 ? (
          <EmptyLine className="p-[0]!">Nobody to choose from.</EmptyLine>
        ) : (
          <PersonChoices
            start
            scrolls={choices.length > 9}
            choices={choices}
            chosenIds={chosen}
            onChosenChange={input.setValue}
            several={several}
            locked={input.disabled}
            label={label}
          />
        )}
        <InputMessage id={`${id}-message`} message={input.message} />
      </div>
    );
  };
}

export const PersonPickerView = pickerView("person");
export const DevicePickerView = pickerView("device");

type SettingsValues = { heading?: unknown; children?: unknown };

export function SettingsFieldsView({
  props,
  buildChild,
}: ViewProps<SettingsValues>) {
  return (
    <SettingsGroup onGlass heading={plainText(props.heading)}>
      {buildChildren(props.children, buildChild).map((child, index) => (
        <SettingsLine key={index}>{child}</SettingsLine>
      ))}
    </SettingsGroup>
  );
}
