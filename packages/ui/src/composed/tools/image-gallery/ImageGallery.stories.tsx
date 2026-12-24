import { CaretDown, Images, Plus, Trash } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Label, Path } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { Select } from "../../../core/select/Select";
import { Cell, Cells, OnBackdrop } from "../../../core/story/stories";
import { Surface } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import {
  GalleryAddTile,
  GalleryFailedTile,
  type GalleryImage,
  GalleryListItem,
  GalleryPicture,
  GalleryStrip,
  GalleryUploadTile,
  ImageGallery,
} from "./ImageGallery";

const meta: Meta<typeof ImageGallery> = {
  title: "Tools/Image Gallery",
  component: ImageGallery,
};
export default meta;
type Story = StoryObj<typeof ImageGallery>;

// No photo is kept in the library: a picture is a soft gradient of two colours
// of the design, as a small SVG picture. Colours are the light ones of the
// default accent; an SVG picture cannot follow the theme.
const colours = {
  accent: "#0772B6",
  accent2: "#19B8B0",
  warning: "#9A5B00",
  danger: "#C7352B",
  success: "#167C42",
  text3: "#A1A3A5",
};
const pairs: [string, string][] = [
  [colours.accent, colours.accent2],
  [colours.warning, colours.danger],
  [colours.success, colours.accent2],
  [colours.accent, colours.danger],
  [colours.success, colours.warning],
  [colours.accent2, colours.warning],
  [colours.danger, colours.accent],
  [colours.text3, colours.accent],
];

// 55% of the colour with white, as the pages' soft light in the corner.
function lighten(hex: string): string {
  const parts = [1, 3, 5].map((at) => {
    const value = Number.parseInt(hex.slice(at, at + 2), 16);
    return Math.round(value * 0.55 + 255 * 0.45)
      .toString(16)
      .padStart(2, "0");
  });
  return `#${parts.join("")}`;
}

// The picture of tile 1 to 8, as a data address.
function tile(number: number): string {
  const [a, b] = pairs[(number - 1) % pairs.length] ?? pairs[0] ?? ["", ""];
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 60" preserveAspectRatio="xMidYMid slice">` +
    `<defs><linearGradient id="l" x1=".25" y1=".07" x2=".75" y2=".93"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>` +
    `<radialGradient id="r" gradientUnits="userSpaceOnUse" cx="17.6" cy="10.8" r="1" gradientTransform="translate(17.6 10.8) scale(42 40) translate(-17.6 -10.8)">` +
    `<stop offset="0" stop-color="${lighten(a)}"/><stop offset=".97" stop-color="${lighten(a)}" stop-opacity="0"/></radialGradient></defs>` +
    `<rect width="80" height="60" fill="url(#l)"/><rect width="80" height="60" fill="url(#r)"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

// `count` pictures, going round the eight tiles.
function pictures(count: number): GalleryImage[] {
  return Array.from({ length: count }, (_, at) => ({
    key: `picture-${at}`,
    src: tile((at % 8) + 1),
    name: `Picture ${at + 1}`,
  }));
}

function one(number: number): { src: string; name: string } {
  return { src: tile(number), name: `Picture ${number}` };
}

// Stand-ins for the page's parts that other threads build: the settings group
// and the page head.
function Group({
  label,
  note,
  children,
}: {
  label: string;
  note?: string;
  children: ReactNode;
}) {
  return (
    <section className="flex w-full flex-col gap-2">
      <div>
        <Label kind="section" className="px-[0]!">
          {label}
        </Label>
        {note ? <p className="type-label m-[0] text-text-2">{note}</p> : null}
      </div>
      <Surface className="flex flex-col divide-y divide-line">
        {children}
      </Surface>
    </section>
  );
}

// Stand-in for the list column of the Wallpapers page.
function ListColumn({ children }: { children: ReactNode }) {
  return (
    <Surface className="flex w-[calc(var(--s-16)*4+var(--s-4))] flex-none flex-col gap-2 rounded-lg p-2 in-[.compact]:w-[calc(var(--s-16)*4-var(--s-2))]">
      <div className="px-3 pt-2">
        <span className="type-heading">Wallpapers</span>
      </div>
      <List kind="inset" className="p-[0]!">
        {children}
      </List>
      <div className="pt-1">
        <Button block icon={<Plus />}>
          Add a gallery
        </Button>
      </div>
    </Surface>
  );
}

const stills = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
    focusWithin: ['[data-state="focus"]'],
  },
};

const gap5 = "flex w-full flex-col gap-5";

export const GridOfPictures: Story = {
  name: "Grid of pictures",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <div className={gap5}>
          <Cell caption="Three pictures" width={458}>
            <ImageGallery className="w-full" pictures={pictures(3)} />
          </Cell>
          <Cell caption="Eight pictures" width={458}>
            <ImageGallery className="w-full" pictures={pictures(8)} />
          </Cell>
          <Cell caption="Many pictures: the grid scrolls inside" width={458}>
            <ImageGallery className="w-full" pictures={pictures(39)} scroll />
          </Cell>
        </div>
      </Surface>
    </OnBackdrop>
  ),
};

export const TheAddTile: Story = {
  name: "The add tile",
  parameters: stills,
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Rest" width={168}>
            <GalleryAddTile className="w-full" />
          </Cell>
          <Cell caption="Pointed at" width={168}>
            <GalleryAddTile className="w-full" data-state="hover" />
          </Cell>
          <Cell caption="Focus" width={168}>
            <GalleryAddTile className="w-full" data-state="focus" />
          </Cell>
          <Cell caption="Drop target: files dragged over it" width={168}>
            <GalleryAddTile className="w-full" dropping />
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const APicture: Story = {
  name: "A picture",
  parameters: stills,
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Rest" width={168}>
            <GalleryPicture className="w-full" {...one(1)} />
          </Cell>
          <Cell caption="Pointed at" width={168}>
            <GalleryPicture className="w-full" {...one(2)} data-state="hover" />
          </Cell>
          <Cell caption="Pressed" width={168}>
            <GalleryPicture
              className="w-full"
              {...one(3)}
              data-state="active"
            />
          </Cell>
          <Cell caption="Focus" width={168}>
            <GalleryPicture className="w-full" {...one(4)} data-state="focus" />
          </Cell>
          <Cell caption="Chosen" width={168}>
            <GalleryPicture className="w-full" {...one(5)} chosen />
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

const galleryHint =
  "A gallery is made on the Wallpapers page. Its pictures change by themselves.";

function GalleryChoice() {
  return (
    <div className="px-pad py-3">
      <Select
        label="Gallery"
        hint={galleryHint}
        value="seasons"
        options={[{ value: "seasons", label: "Seasons" }]}
      />
    </div>
  );
}

export const TheStripOnADevicePage: Story = {
  name: "The strip on a device page",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Five pictures and twelve more" width={440}>
            <Group label="Wallpaper gallery">
              <GalleryChoice />
              <GalleryStrip className="px-pad pb-3" pictures={pictures(17)} />
            </Group>
          </Cell>
          <Cell caption="Three pictures" width={440}>
            <Group label="Wallpaper gallery">
              <GalleryChoice />
              <GalleryStrip className="px-pad pb-3" pictures={pictures(3)} />
            </Group>
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const AGalleryInTheList: Story = {
  name: "A gallery in the list",
  // The focus ring of a row is drawn by its button.
  parameters: {
    pseudo: {
      ...stills.pseudo,
      focusVisible: ['[data-state="focus"] button'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Used by devices, one chosen">
        <ListColumn>
          <GalleryListItem
            selected
            cover={tile(1)}
            name="Seasons"
            description="24 pictures"
            usedBy={["Kitchen tablet", "Hall tablet"]}
          />
          <GalleryListItem
            cover={tile(4)}
            name="Family"
            description="8 pictures"
            usedBy={["All devices"]}
          />
          <GalleryListItem
            cover={tile(2)}
            name="Holidays"
            description="Not used yet"
          />
          <GalleryListItem
            cover={tile(5)}
            name="Photos from the long summer trip to the coast"
            description="112 pictures"
            usedBy={["Kitchen tablet", "Living room display", "+2"]}
          />
        </ListColumn>
      </Cell>
      <Cell caption="Pointed at, focus">
        <ListColumn>
          <GalleryListItem
            data-state="hover"
            cover={tile(2)}
            name="Seasons"
            description="24 pictures"
            usedBy={["Kitchen tablet"]}
          />
          <GalleryListItem
            data-state="focus"
            cover={tile(4)}
            name="Family"
            description="8 pictures"
            usedBy={["All devices"]}
          />
          <GalleryListItem
            cover={tile(6)}
            name="Holidays"
            description="3 pictures"
          />
        </ListColumn>
      </Cell>
    </OnBackdrop>
  ),
};

function MembersMayAdd() {
  return (
    <Group label="Who can add" note="The admin always can.">
      <Setting
        disabled
        title={
          <span className="flex items-center gap-2">
            Members can add pictures
            <Chip>Later</Chip>
          </span>
        }
        description="Guests cannot."
      >
        <Toggle disabled aria-label="Members can add pictures" />
      </Setting>
    </Group>
  );
}

export const MembersMayAddPictures: Story = {
  name: "Members may add pictures",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cell caption="Not available yet" width={440}>
          <MembersMayAdd />
        </Cell>
      </Surface>
    </OnBackdrop>
  ),
};

export const OnTheAdminPage: Story = {
  name: "On the admin page",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <div className="flex w-[458px] max-w-full flex-col gap-4">
          <div className="flex items-start gap-3">
            <span className="grid size-12 flex-none place-items-center rounded-lg bg-accent-soft text-accent-text [&>svg]:size-icon">
              <Images />
            </span>
            <div className="flex min-w-[0] flex-col gap-1">
              <Path parts={["Wallpapers", "Seasons"]} />
              <h2 className="type-title m-[0]">Seasons</h2>
              <p className="type-label m-[0] text-text-2">
                The pictures shown behind the glass on the household devices
                that use it.
              </p>
            </div>
          </div>
          <div className="flex flex-col gap-5">
            <Group
              label="Pictures"
              note="Photos in the common formats can be added. They are scaled down and cropped to fill the screen, with the centre kept."
            >
              <ImageGallery pictures={pictures(8)} />
            </Group>
            <Group label="Changing">
              <div className="px-pad py-3">
                <Select
                  label="Change the picture every"
                  hint="From one minute to a day."
                  value="5"
                  options={[{ value: "5", label: "5 minutes" }]}
                />
              </div>
              <Setting
                disabled
                title={
                  <span className="flex items-center gap-2">
                    Members can add pictures
                    <Chip>Later</Chip>
                  </span>
                }
                description="Guests cannot."
              >
                <Toggle disabled aria-label="Members can add pictures" />
              </Setting>
            </Group>
            <Group label="Used on">
              <div className="flex flex-col gap-1 px-pad py-3">
                <span className="flex flex-wrap gap-1">
                  <Chip>Kitchen tablet</Chip>
                  <Chip>Hall tablet</Chip>
                </span>
                <span className="type-label text-text-2">
                  A gallery is assigned on a device's page.
                </span>
              </div>
            </Group>
            <Group label="Dangerous actions" note="These cannot be undone.">
              <Row
                danger
                leading={<Trash />}
                title="Remove this gallery"
                description="Deletes the gallery. The photos stay where they are."
                end={
                  <span aria-hidden="true" className="flex text-text-3">
                    <Icon icon={CaretDown} small />
                  </span>
                }
                onClick={() => {}}
              />
            </Group>
          </div>
        </div>
      </Surface>
    </OnBackdrop>
  ),
};

export const NarrowWidth: Story = {
  name: "Narrow width",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Two columns, 320 wide" width={320}>
            <Group label="Pictures">
              <ImageGallery pictures={pictures(5)} />
            </Group>
          </Cell>
          <Cell caption="Two columns, many pictures" width={320}>
            <Group label="Pictures">
              <ImageGallery pictures={pictures(19)} scroll />
            </Group>
          </Cell>
          <Cell caption="The strip, wrapped" width={240}>
            <Group label="Wallpaper gallery">
              <GalleryStrip className="px-pad py-3" pictures={pictures(17)} />
            </Group>
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const RemovingAndMovingAPicture: Story = {
  name: "Removing and moving a picture",
  parameters: stills,
  render: () => {
    const some = pictures(6);
    return (
      <OnBackdrop>
        <Surface className="w-fit max-w-full p-4">
          <Cells align="top">
            <Cell caption="Pointer: pointed at and focus" width={300}>
              <div className="grid w-full grid-cols-2 gap-2 px-pad py-3">
                <GalleryPicture {...one(1)} onRemove={() => {}} />
                <GalleryPicture
                  {...one(2)}
                  onRemove={() => {}}
                  data-state="hover"
                />
                <GalleryPicture
                  {...one(3)}
                  onRemove={() => {}}
                  data-state="focus"
                />
                <GalleryPicture {...one(4)} onRemove={() => {}} />
              </div>
            </Cell>
            <Cell caption="Touch: held, then the menu" width={340}>
              <ImageGallery
                className="w-full"
                pictures={some.slice(0, 5)}
                columns={3}
                chosenKey="picture-1"
                menu={{ pictureKey: "picture-1", top: 58, left: 80 }}
                onMenuChange={() => {}}
                onPictureMoveFirst={() => {}}
              />
            </Cell>
            <Cell caption="After a removal" width={340}>
              <ImageGallery
                className="w-full"
                pictures={some.slice(0, 2)}
                columns={3}
                note="Picture removed."
                onUndo={() => {}}
              />
            </Cell>
          </Cells>
        </Surface>
      </OnBackdrop>
    );
  },
};

function MovablePictures() {
  const [shown, setShown] = useState(() => pictures(6));
  return (
    <ImageGallery
      className="w-full"
      pictures={shown}
      columns={3}
      onPictureRemove={(key) =>
        setShown(shown.filter((picture) => picture.key !== key))
      }
      onPicturesReorder={(keys) =>
        setShown(
          keys.flatMap((key) => shown.find((one) => one.key === key) ?? []),
        )
      }
    />
  );
}

export const DraggingAPicture: Story = {
  name: "Dragging a picture",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Drag one, or press Space and the arrows" width={440}>
            <MovablePictures />
          </Cell>
          <Cell caption="Where it lands" width={200}>
            <div className="w-full px-pad py-3">
              <GalleryPicture {...one(5)} movable landing />
            </div>
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const APictureBeingAdded: Story = {
  name: "A picture being added",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Two being added, one failed" width={460}>
            <ImageGallery
              className="w-full"
              pictures={pictures(2)}
              columns={3}
              uploads={[
                { key: "a", status: "adding", progress: 30, src: tile(3) },
                { key: "b", status: "adding", progress: 80, src: tile(3) },
                { key: "c", status: "failed" },
              ]}
              onUploadRetry={() => {}}
            />
          </Cell>
          <Cell caption="One tile, close up">
            <div className="w-[168px]">
              <GalleryUploadTile progress={60} src={tile(3)} />
            </div>
          </Cell>
          <Cell caption="Failed, close up">
            <div className="w-[168px]">
              <GalleryFailedTile onTryAgain={() => {}} />
            </div>
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const AGalleryWithNoPictures: Story = {
  name: "A gallery with no pictures",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Wide" width={458}>
            <ImageGallery
              className="w-full"
              pictures={[]}
              emptyText="No pictures yet. Add some, and the devices that use this gallery will show them. Until then they show the plain backdrop."
            />
          </Cell>
          <Cell caption="Narrow" width={300}>
            <ImageGallery className="w-full" pictures={[]} />
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Gallery" width={480}>
            <ImageGallery className="w-full" pictures={pictures(6)} />
          </Cell>
          <Cell caption="Strip" width={440}>
            <GalleryStrip className="p-3" pictures={pictures(17)} />
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnBackdrop>
      <Surface className="w-fit max-w-full p-4">
        <Cells align="top">
          <Cell caption="Menu, no blur" width={340}>
            <ImageGallery
              className="w-full"
              pictures={pictures(5)}
              columns={3}
              chosenKey="picture-1"
              menu={{ pictureKey: "picture-1", top: 58, left: 80 }}
              onMenuChange={() => {}}
              onPictureMoveFirst={() => {}}
            />
          </Cell>
          <Cell caption="Drop target" width={168}>
            <GalleryAddTile className="w-full" dropping />
          </Cell>
        </Cells>
      </Surface>
    </OnBackdrop>
  ),
};
