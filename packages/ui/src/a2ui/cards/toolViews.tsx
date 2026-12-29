// The pickers, whose choices the server fills in, and the settings group.

import {
  Browser,
  Desktop,
  DeviceMobile,
  DeviceTablet,
  SlidersHorizontal,
} from "@heem/assets/icons";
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
  /** The room a device is in. */
  room_name?: string;
  kind?: "personal" | "household";
  form?: "phone" | "tablet" | "desktop" | "web_app" | "admin_panel";
};

/**
 * The form of a device when it said one. Else the icon the device list has for
 * its kind.
 */
function deviceIconOf({ kind, form }: ServerChoice) {
  if (form === "phone") return DeviceMobile;
  if (form === "tablet") return DeviceTablet;
  if (form === "desktop") return Desktop;
  if (form === "web_app") return Browser;
  if (form === "admin_panel") return SlidersHorizontal;
  return kind === "household" ? DeviceTablet : Desktop;
}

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
    const offered = Array.isArray(props.choices) ? props.choices : [];
    // Two devices look the same with one name, one icon and one room.
    const sameLook = (one: ServerChoice, other: ServerChoice) =>
      plainText(one.name) === plainText(other.name) &&
      deviceIconOf(one) === deviceIconOf(other) &&
      plainText(one.room_name) === plainText(other.room_name);
    const choices: PickerChoice[] = offered.map((choice) => {
      const name = plainText(choice.name);
      const shared = offered.some(
        (other) => other.id !== choice.id && plainText(other.name) === name,
      );
      const alike =
        kind === "device"
          ? offered.filter((other) => sameLook(other, choice))
          : [];
      return {
        id: choice.id,
        // Devices that still look the same are numbered in the list's order.
        name:
          alike.length > 1
            ? `${name}, ${alike.indexOf(choice) + 1} of ${alike.length}`
            : name,
        ...(kind === "device"
          ? {
              deviceIcon: <Icon icon={deviceIconOf(choice)} />,
              // Two of one name are told apart by their rooms.
              note: shared
                ? plainText(choice.room_name) || undefined
                : undefined,
            }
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
          <EmptyLine className="p-[0]!">
            {kind === "device" ? "No devices" : "Nobody to choose from."}
          </EmptyLine>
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
