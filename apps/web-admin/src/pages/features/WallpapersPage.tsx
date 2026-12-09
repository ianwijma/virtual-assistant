import { Trash } from "@heem/assets/icons";
import {
  Button,
  Chip,
  DangerSection,
  Icon,
  ImageGallery,
  ListColumn,
  Select,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  type FeaturesInterface,
  gradientPicture,
  type WallpaperGalleries,
  type WallpaperGallery,
} from "./features";
import { useDraft } from "./useDraft";

/** From 1 minute to 1 day. */
const INTERVAL_OPTIONS = [
  { value: "1", label: "Every minute" },
  { value: "5", label: "Every 5 minutes" },
  { value: "15", label: "Every 15 minutes" },
  { value: "30", label: "Every 30 minutes" },
  { value: "60", label: "Every hour" },
  { value: "360", label: "Every 6 hours" },
  { value: "720", label: "Every 12 hours" },
  { value: "1440", label: "Every day" },
];

// The mock has no upload: an added file becomes a gradient picture with its name.
const NEW_PICTURE_COLOURS = [
  ["#f2c14e", "#c4452d"],
  ["#7fd1ae", "#2a6f6b"],
  ["#b79ced", "#3b2e7e"],
];

function nextPictureKey(gallery: WallpaperGallery): string {
  const numbers = gallery.pictures.map(
    (picture) => Number(picture.pictureKey.split("-")[1]) || 0,
  );
  return `picture-${Math.max(0, ...numbers) + 1}`;
}

function GalleryEditor(props: {
  gallery: WallpaperGallery;
  householdDeviceNames: string[];
  onChange: (next: WallpaperGallery) => void;
  onRemoveGallery: () => void;
}) {
  const { gallery, householdDeviceNames, onChange, onRemoveGallery } = props;
  const freeDevices = householdDeviceNames.filter(
    (name) => !gallery.deviceNames.includes(name),
  );
  const addFiles = (files: File[]) => {
    let pictures = gallery.pictures;
    for (const file of files) {
      const colours =
        NEW_PICTURE_COLOURS[pictures.length % NEW_PICTURE_COLOURS.length] ?? [];
      pictures = [
        ...pictures,
        {
          pictureKey: nextPictureKey({ ...gallery, pictures }),
          name: file.name,
          src: gradientPicture(colours[0] ?? "#888", colours[1] ?? "#444"),
        },
      ];
    }
    onChange({ ...gallery, pictures });
  };
  return (
    <>
      <SettingsGroup
        heading="Pictures"
        sentence="The devices that use this gallery show these pictures."
      >
        <ImageGallery
          pictures={gallery.pictures.map((picture) => ({
            key: picture.pictureKey,
            src: picture.src,
            name: picture.name,
          }))}
          onFilesAdd={addFiles}
          onPictureRemove={(pictureKey) =>
            onChange({
              ...gallery,
              pictures: gallery.pictures.filter(
                (picture) => picture.pictureKey !== pictureKey,
              ),
            })
          }
        />
      </SettingsGroup>
      <SettingsGroup
        heading="Devices"
        sentence="The devices that show this gallery."
      >
        <SettingsLine>
          <div className="flex flex-wrap items-center gap-2">
            {gallery.deviceNames.length === 0 ? (
              <span className="type-body text-text-2">
                No device uses this gallery.
              </span>
            ) : null}
            {gallery.deviceNames.map((name) => (
              <span key={name} className="inline-flex items-center gap-1">
                <Chip>{name}</Chip>
                <Button
                  kind="quiet"
                  size="small"
                  aria-label={`Remove ${name} from this gallery`}
                  onClick={() =>
                    onChange({
                      ...gallery,
                      deviceNames: gallery.deviceNames.filter(
                        (one) => one !== name,
                      ),
                    })
                  }
                >
                  Remove
                </Button>
              </span>
            ))}
          </div>
        </SettingsLine>
        {freeDevices.length > 0 ? (
          <SettingsLine>
            <Select
              label="Add a device"
              placeholder="Choose a device"
              value=""
              options={freeDevices.map((name) => ({
                value: name,
                label: name,
              }))}
              onValueChange={(name) =>
                onChange({
                  ...gallery,
                  deviceNames: [...gallery.deviceNames, name],
                })
              }
            />
          </SettingsLine>
        ) : null}
      </SettingsGroup>
      <SettingsGroup heading="Changing pictures">
        <SettingsLine>
          <Select
            label="Change the picture"
            options={INTERVAL_OPTIONS}
            value={String(gallery.changeEveryMinutes)}
            onValueChange={(value) =>
              onChange({ ...gallery, changeEveryMinutes: Number(value) })
            }
          />
        </SettingsLine>
      </SettingsGroup>
      <DangerSection
        actions={[
          {
            id: "remove-gallery",
            icon: <Icon icon={Trash} />,
            title: "Remove gallery",
            summary: "Removes the gallery and its pictures.",
            consequence: `The gallery ${gallery.name} and its ${gallery.pictures.length} pictures are removed. Its devices go back to their own wallpaper. This happens at once.`,
            word: "Remove",
          },
        ]}
        onConfirm={onRemoveGallery}
      />
    </>
  );
}

/** "1 device", "2 devices". */
function counted(amount: number, noun: string): string {
  return `${amount} ${noun}${amount === 1 ? "" : "s"}`;
}

/** The galleries on the left, the chosen gallery's page on the right. */
export function WallpapersView({
  draft,
  onChange,
  onRemoveGallery,
}: ViewProps<WallpaperGalleries> & {
  /** Removing a gallery acts at once: it is not an edit of the draft. */
  onRemoveGallery?: (galleryKey: string) => void;
}) {
  const [chosenKey, setChosenKey] = useState<string>();
  const gallery =
    draft.galleries.find((one) => one.galleryKey === chosenKey) ??
    draft.galleries[0];
  return (
    <div className="flex min-w-0 gap-4">
      <ListColumn
        title="Galleries"
        emptyLine="No galleries yet."
        groups={[
          {
            id: "galleries",
            items: draft.galleries.map((one) => ({
              id: one.galleryKey,
              title: one.name,
              description: `${counted(one.pictures.length, "picture")} · ${counted(one.deviceNames.length, "device")}`,
            })),
          },
        ]}
        selectedId={gallery?.galleryKey}
        onSelect={setChosenKey}
      />
      {gallery ? (
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <h2 className="type-heading m-0">{gallery.name}</h2>
          <GalleryEditor
            key={gallery.galleryKey}
            gallery={gallery}
            householdDeviceNames={draft.householdDeviceNames}
            onChange={(next) =>
              onChange({
                ...draft,
                galleries: draft.galleries.map((one) =>
                  one.galleryKey === next.galleryKey ? next : one,
                ),
              })
            }
            onRemoveGallery={() => {
              setChosenKey(undefined);
              onRemoveGallery?.(gallery.galleryKey);
            }}
          />
        </div>
      ) : null}
    </div>
  );
}

export function WallpapersPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadWallpapers(),
    (wallpapers) => features.saveWallpapers(wallpapers),
  );
  const { applyToBoth, showProblem } = state;
  return (
    <FeaturePage
      path={["Wallpapers"]}
      title="Wallpapers"
      sentence="Galleries of pictures, and the devices that show them."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <WallpapersView
          draft={draft}
          onChange={onChange}
          onRemoveGallery={(galleryKey) => {
            // Acts at once: the save bar does not count it.
            features.removeWallpaperGallery(galleryKey).then(
              () =>
                applyToBoth((value) => ({
                  ...value,
                  galleries: value.galleries.filter(
                    (one) => one.galleryKey !== galleryKey,
                  ),
                })),
              showProblem,
            );
          }}
        />
      )}
    </FeaturePage>
  );
}
