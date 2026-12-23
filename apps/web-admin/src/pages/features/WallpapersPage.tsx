import { Trash } from "@heem/assets/icons";
import {
  Button,
  Chip,
  DangerSection,
  Field,
  type GalleryMenu,
  Icon,
  ImageGallery,
  ListColumn,
  Select,
  Setting,
  SettingsGroup,
  SettingsLine,
  Toggle,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  type FeaturesInterface,
  isNewKey,
  newKey,
  pictureRefusal,
  type WallpaperGalleries,
  type WallpaperGallery,
  type WallpaperPicture,
} from "./features";
import { useDraft } from "./useDraft";
import { usePictureUrls } from "./usePictureUrls";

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

/** What a gallery that was just made holds. */
function newGallery(): WallpaperGallery {
  return {
    galleryKey: newKey(),
    name: "New gallery",
    pictures: [],
    deviceKeys: [],
    allHouseholdDevices: false,
    changeEveryMinutes: 5,
    membersMayAdd: false,
  };
}

/** The line under the pictures: what was refused, or what can be undone. */
type Note = {
  line: string;
  removed?: { picture: WallpaperPicture; at: number };
};

function GalleryEditor(props: {
  gallery: WallpaperGallery;
  householdDevices: WallpaperGalleries["householdDevices"];
  saving: boolean;
  urlOf: (picture: WallpaperPicture) => string;
  onChange: (next: WallpaperGallery) => void;
  onRemoveGallery: () => void;
}) {
  const {
    gallery,
    householdDevices,
    saving,
    urlOf,
    onChange,
    onRemoveGallery,
  } = props;
  const [note, setNote] = useState<Note>();
  const [menu, setMenu] = useState<GalleryMenu | null>(null);
  // What was removed before a save cannot be undone after it.
  useEffect(() => {
    if (saving) setNote(undefined);
  }, [saving]);

  const chosen = householdDevices.filter((device) =>
    gallery.deviceKeys.includes(device.deviceKey),
  );
  const free = householdDevices.filter(
    (device) => !gallery.deviceKeys.includes(device.deviceKey),
  );
  /** The devices in the household's order, so a choice taken back is no change. */
  const assign = (has: (deviceKey: string) => boolean) =>
    onChange({
      ...gallery,
      deviceKeys: householdDevices
        .map((device) => device.deviceKey)
        .filter(has),
    });

  const addFiles = (files: File[]) => {
    if (saving) return;
    const added: WallpaperPicture[] = [];
    const refused: string[] = [];
    for (const file of files) {
      const why = pictureRefusal(file);
      if (why) refused.push(`${file.name} was not added: ${why}.`);
      else added.push({ pictureKey: newKey(), file });
    }
    if (added.length > 0) {
      onChange({ ...gallery, pictures: [...gallery.pictures, ...added] });
    }
    setNote(refused.length > 0 ? { line: refused.join(" ") } : undefined);
  };
  const removePicture = (pictureKey: string) => {
    const at = gallery.pictures.findIndex(
      (picture) => picture.pictureKey === pictureKey,
    );
    const picture = gallery.pictures[at];
    if (!picture) return;
    onChange({
      ...gallery,
      pictures: gallery.pictures.filter((one) => one !== picture),
    });
    setNote({ line: "Picture removed.", removed: { picture, at } });
  };
  const removed = note?.removed;
  // Discard brings a removed picture back: then there is nothing to undo.
  const stillGone =
    removed !== undefined &&
    !gallery.pictures.some(
      (picture) => picture.pictureKey === removed.picture.pictureKey,
    );
  const undo = () => {
    if (!removed) return;
    const pictures = [...gallery.pictures];
    pictures.splice(removed.at, 0, removed.picture);
    onChange({ ...gallery, pictures });
    setNote(undefined);
  };

  return (
    <>
      <SettingsGroup
        heading="Pictures"
        sentence="JPEG, PNG or WebP photos of up to 20 MB each."
      >
        <ImageGallery
          pictures={gallery.pictures.map((picture, at) => ({
            key: picture.pictureKey,
            src: urlOf(picture),
            name: `Picture ${at + 1}`,
          }))}
          onFilesAdd={addFiles}
          onPictureRemove={removePicture}
          menu={menu}
          onMenuChange={setMenu}
          note={removed && !stillGone ? undefined : note?.line}
          onUndo={stillGone ? undo : undefined}
        />
      </SettingsGroup>
      <div className="grid items-start gap-4 xl:grid-cols-2">
        <SettingsGroup
          heading="Devices"
          sentence="A device shows one gallery: choosing it here takes it from the other one."
        >
          <Setting
            title="All household devices"
            description="A device with a gallery of its own shows that one."
          >
            <Toggle
              aria-label="All household devices"
              checked={gallery.allHouseholdDevices}
              onCheckedChange={(allHouseholdDevices) =>
                onChange({ ...gallery, allHouseholdDevices })
              }
            />
          </Setting>
          <SettingsLine>
            <div className="flex flex-wrap items-center gap-2">
              {chosen.length === 0 ? (
                <span className="type-body text-text-2">
                  No device is chosen.
                </span>
              ) : null}
              {chosen.map((device) => (
                <span
                  key={device.deviceKey}
                  className="inline-flex items-center gap-1"
                >
                  <Chip>{device.deviceName}</Chip>
                  <Button
                    kind="quiet"
                    size="small"
                    aria-label={`Remove ${device.deviceName} from this gallery`}
                    onClick={() =>
                      assign(
                        (key) =>
                          key !== device.deviceKey &&
                          gallery.deviceKeys.includes(key),
                      )
                    }
                  >
                    Remove
                  </Button>
                </span>
              ))}
            </div>
          </SettingsLine>
          {free.length > 0 ? (
            <SettingsLine>
              <Select
                label="Add a device"
                placeholder="Choose a device"
                value=""
                options={free.map((device) => ({
                  value: device.deviceKey,
                  label: device.deviceName,
                }))}
                onValueChange={(added) =>
                  assign(
                    (key) => key === added || gallery.deviceKeys.includes(key),
                  )
                }
              />
            </SettingsLine>
          ) : null}
        </SettingsGroup>
        <SettingsGroup heading="Gallery">
          <SettingsLine>
            <Field
              label="Name"
              value={gallery.name}
              message={
                gallery.name.trim() === ""
                  ? "A gallery needs a name."
                  : undefined
              }
              onValueChange={(name) => onChange({ ...gallery, name })}
            />
          </SettingsLine>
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
          <Setting title="Members may add pictures">
            <Toggle
              aria-label="Members may add pictures"
              checked={gallery.membersMayAdd}
              onCheckedChange={(membersMayAdd) =>
                onChange({ ...gallery, membersMayAdd })
              }
            />
          </Setting>
        </SettingsGroup>
      </div>
      {/* A gallery that is not saved yet goes with Discard. */}
      {isNewKey(gallery.galleryKey) ? null : (
        <DangerSection
          actions={[
            {
              id: "remove-gallery",
              icon: <Icon icon={Trash} />,
              title: "Remove gallery",
              summary: "Removes the gallery and its pictures.",
              consequence: `The gallery ${gallery.name} and its pictures are removed. Devices that showed it show the gallery of all household devices, or the plain backdrop. This happens at once.`,
              word: "Remove",
            },
          ]}
          onConfirm={onRemoveGallery}
        />
      )}
    </>
  );
}

/** "1 device", "2 devices". */
function counted(amount: number, noun: string): string {
  return `${amount} ${noun}${amount === 1 ? "" : "s"}`;
}

const noFile = async () => undefined;

/** The galleries on the left, the chosen gallery's page on the right. */
export function WallpapersView({
  draft,
  onChange,
  saving = false,
  readPicture = noFile,
  onRemoveGallery,
}: ViewProps<WallpaperGalleries> & {
  saving?: boolean;
  /** The file of a stored picture, to show it. */
  readPicture?: (pictureKey: string) => Promise<Blob | undefined>;
  /** Removing a gallery acts at once: it is not an edit of the draft. */
  onRemoveGallery?: (galleryKey: string) => void;
}) {
  const [chosen, setChosen] = useState<{ key: string; at: number }>();
  // A gallery that was just saved has a new key: it keeps its place.
  const gallery =
    draft.galleries.find((one) => one.galleryKey === chosen?.key) ??
    draft.galleries[chosen?.at ?? 0] ??
    draft.galleries[0];
  const urlOf = usePictureUrls(gallery?.pictures ?? [], readPicture);
  const choose = (key: string) =>
    setChosen({
      key,
      at: draft.galleries.findIndex((one) => one.galleryKey === key),
    });
  return (
    <div className="flex min-w-0 flex-col gap-4 md:flex-row">
      <ListColumn
        className="max-md:w-full"
        title="Galleries"
        emptyLine="No galleries yet."
        groups={[
          {
            id: "galleries",
            items: draft.galleries.map((one) => ({
              id: one.galleryKey,
              title: one.name,
              description: `${counted(one.pictures.length, "picture")} · ${
                one.allHouseholdDevices
                  ? "all devices"
                  : counted(one.deviceKeys.length, "device")
              }`,
            })),
          },
        ]}
        selectedId={gallery?.galleryKey}
        onSelect={choose}
        addLabel="Make a gallery"
        onAdd={() => {
          const made = newGallery();
          onChange({ ...draft, galleries: [...draft.galleries, made] });
          setChosen({ key: made.galleryKey, at: draft.galleries.length });
        }}
      />
      {gallery ? (
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <h2 className="type-heading m-0 break-words">{gallery.name}</h2>
          <GalleryEditor
            key={gallery.galleryKey}
            gallery={gallery}
            householdDevices={draft.householdDevices}
            saving={saving}
            urlOf={urlOf}
            onChange={(next) =>
              onChange({
                ...draft,
                galleries: draft.galleries.map((one) =>
                  one.galleryKey === next.galleryKey
                    ? next
                    : {
                        ...one,
                        // A device shows one gallery: the others lose it.
                        deviceKeys: one.deviceKeys.filter(
                          (key) => !next.deviceKeys.includes(key),
                        ),
                        allHouseholdDevices:
                          one.allHouseholdDevices && !next.allHouseholdDevices,
                      },
                ),
              })
            }
            onRemoveGallery={() => {
              setChosen(undefined);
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
  const { applyToBoth, showProblem, saving } = state;
  return (
    <FeaturePage
      path={["Wallpapers"]}
      title="Wallpapers"
      sentence="Galleries of pictures, and the devices that show them."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        // Nothing is edited while a save is on its way.
        <fieldset disabled={saving} className="contents">
          <WallpapersView
            draft={draft}
            onChange={onChange}
            saving={saving}
            readPicture={features.readWallpaperPicture}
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
        </fieldset>
      )}
    </FeaturePage>
  );
}
