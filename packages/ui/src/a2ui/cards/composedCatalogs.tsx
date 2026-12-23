// The two catalogues of a composed card, drawn with our own components: A2UI's
// basic one and ours. Each view is tied to the schema the server checks with.

import type { ReactCatalogComponent } from "@a2ui/react";
import { basicCatalog, OpenUrlApi } from "@a2ui/web_core/catalogs/basic/v1";
import {
  Catalog,
  type ComponentApi,
  createFunctionImplementation,
} from "@a2ui/web_core/v1_0";
import type { ComponentType } from "react";
import {
  CardView,
  ColumnView,
  DividerView,
  ListView,
  ModalView,
  RowView,
  TabsView,
} from "./BaseContents";
import {
  ButtonView,
  CheckBoxView,
  ChoicePickerView,
  DateTimeInputView,
  LabelView,
  RadioChoicesView,
  SegmentedView,
  SelectView,
  SliderView,
  TextFieldView,
  ToggleView,
} from "./BaseInputs";
import { drawn, type ViewProps } from "./drawing";
import { EmailCardView } from "./email";
import { householdView, notificationView } from "./household";
import { MediaPlayerView } from "./MediaPlayer";
import { AudioPlayerView, ImageView, VideoView } from "./media";
import {
  basicComponentApis,
  cardComponents,
  cardsCatalogId,
  toolComponents,
} from "./schemas";
import { IconView, TextView } from "./textAndIcons";
import {
  DevicePickerView,
  PersonPickerView,
  SettingsFieldsView,
} from "./toolViews";
import { webAddress } from "./webAddress";

// biome-ignore lint/suspicious/noExplicitAny: each view names the values it reads; the schema checked them
type AnyView = ComponentType<ViewProps<any>>;

const basicViews: Record<string, AnyView> = {
  Text: TextView,
  Image: ImageView,
  Icon: IconView,
  Video: VideoView,
  AudioPlayer: AudioPlayerView,
  Row: RowView,
  Column: ColumnView,
  List: ListView,
  Card: CardView,
  Tabs: TabsView,
  Modal: ModalView,
  Divider: DividerView,
  Button: ButtonView,
  TextField: TextFieldView,
  CheckBox: CheckBoxView,
  ChoicePicker: ChoicePickerView,
  Slider: SliderView,
  DateTimeInput: DateTimeInputView,
};

const cardViews: Record<string, AnyView> = {
  Label: LabelView,
  Select: SelectView,
  Toggle: ToggleView,
  Segmented: SegmentedView,
  RadioChoices: RadioChoicesView,
  TimerCard: householdView("TimerCard"),
  AlarmCard: householdView("AlarmCard"),
  ReminderCard: householdView("ReminderCard"),
  Checklist: householdView("Checklist"),
  Note: householdView("Note"),
  NotificationCard: notificationView("NotificationCard"),
  ApprovalPrompt: notificationView("ApprovalPrompt"),
  PersonPicker: PersonPickerView,
  DevicePicker: DevicePickerView,
  SettingsFields: SettingsFieldsView,
  MediaPlayer: MediaPlayerView,
  EmailCard: EmailCardView,
};

function drawAll(
  schemas: Iterable<ComponentApi>,
  views: Record<string, AnyView>,
) {
  return [...schemas].map((api) => {
    const view = views[api.name];
    if (!view) throw new Error(`nothing draws the component ${api.name}`);
    return drawn(api, view);
  });
}

const basicComponents = drawAll(basicComponentApis, basicViews);
const ourComponents = drawAll(
  [...cardComponents, ...toolComponents],
  cardViews,
);

/**
 * The catalogues for one card. `openUrl` gets an address only for a press: a
 * call anywhere else, such as in a text, runs while drawing and does nothing.
 */
export function composedCatalogs(
  openUrl: (address: string) => void,
): Catalog<ReactCatalogComponent>[] {
  const openOnPress = createFunctionImplementation(
    OpenUrlApi,
    ({ url }, context) => {
      if (!context.isUserActivated) return;
      if (navigator.userActivation?.isActive !== true) return;
      const address = webAddress(url);
      if (address) openUrl(address);
    },
  );
  const functions = [...basicCatalog.functions.values()].map((known) =>
    known.name === OpenUrlApi.name ? openOnPress : known,
  );
  return [
    basicCatalog.copyWith<ReactCatalogComponent>({
      components: basicComponents,
      functions,
    }),
    new Catalog<ReactCatalogComponent>(
      cardsCatalogId,
      "1.0",
      ourComponents,
      [],
    ),
  ];
}
