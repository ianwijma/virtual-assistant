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
import { useEffect, useRef, useState } from "react";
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

/**
 * `value` without a gallery that was removed at once. A device, or all
 * household devices, that was moved to it here and is not saved yet goes back
 * to the gallery `saved` has it in: the person did not take it from there.
 */
export function withoutGallery(
  value: WallpaperGalleries,
  saved: WallpaperGalleries,
  galleryKey: string,
): WallpaperGalleries {
  const removed = value.galleries.find((one) => one.galleryKey === galleryKey);
  const galleries = value.galleries.filter(
    (one) => one.galleryKey !== galleryKey,
  );
  if (!removed) return { ...value, galleries };
  return {
    ...value,
    galleries: galleries.map((gallery) => {
      const was = saved.galleries.find(
        (one) => one.galleryKey === gallery.galleryKey,
      );
      if (!was) return gallery;
      const allHouseholdDevices =
        gallery.allHouseholdDevices ||
        (removed.allHouseholdDevices && was.allHouseholdDevices);
      const back = was.deviceKeys.filter((key) =>
        removed.deviceKeys.includes(key),
      );
      if (back.length === 0) return { ...gallery, allHouseholdDevices };
      const wanted = new Set([...gallery.deviceKeys, ...back]);
      // In the saved order when that is all of them, so it counts as no change.
      const asSaved = was.deviceKeys.filter((key) => wanted.has(key));
      const deviceKeys =
        asSaved.length === wanted.size
          ? asSaved
          : value.householdDevices
              .map((device) => device.deviceKey)
              .filter((key) => wanted.has(key));
      return { ...gallery, deviceKeys, allHouseholdDevices };
    }),
  };
}

/** The line under the pictures: what was refused, or what can be undone. */
type Note = {
  line: string;
  removed?: { picture: WallpaperPicture; at: number };
};

/** How far the new pictures of the running save are, by their key. */
type Sent = Record<string, number | "stored">;

const NOTHING_SENT: Sent = {};

function GalleryEditor(props: {
  gallery: WallpaperGallery;
  householdDevices: WallpaperGalleries["householdDevices"];
  saving: boolean;
  sent: Sent;
  urlOf: (picture: WallpaperPicture) => string;
  note: Note | undefined;
  onNoteChange: (note: Note | undefined) => void;
  onChange: (next: WallpaperGallery) => void;
  onRemoveGallery: () => void;
}) {
  const {
    gallery,
    householdDevices,
    saving,
    sent,
    urlOf,
    note,
    onNoteChange: setNote,
    onChange,
    onRemoveGallery,
  } = props;
  const [menu, setMenu] = useState<GalleryMenu | null>(null);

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
    // A focused picture takes the Delete key also inside a disabled fieldset.
    if (saving) return;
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
    if (saving || !removed) return;
    const pictures = [...gallery.pictures];
    pictures.splice(removed.at, 0, removed.picture);
    onChange({ ...gallery, pictures });
    setNote(undefined);
  };

  /** While a save runs, a new picture the server does not have yet. */
  const onItsWay = (picture: WallpaperPicture) =>
    saving &&
    picture.file !== undefined &&
    sent[picture.pictureKey] !== "stored";

  return (
    <>
      <SettingsGroup
        heading="Pictures"
        sentence="JPEG, PNG or WebP photos of up to 20 MB each."
      >
        <ImageGallery
          pictures={gallery.pictures.flatMap((picture, at) =>
            onItsWay(picture)
              ? []
              : {
                  key: picture.pictureKey,
                  src: urlOf(picture),
                  name: `Picture ${at + 1}`,
                },
          )}
          uploads={gallery.pictures.filter(onItsWay).map((picture) => ({
            key: picture.pictureKey,
            status: "adding",
            // One that still waits for its turn has an empty line.
            progress: Number(sent[picture.pictureKey] ?? 0),
            src: urlOf(picture),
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
  saved,
  onChange,
  saving = false,
  sent = NOTHING_SENT,
  readPicture = noFile,
  onRemoveGallery,
}: ViewProps<WallpaperGalleries> & {
  /** What the server holds: Discard brings it back. */
  saved?: WallpaperGalleries;
  saving?: boolean;
  sent?: Sent;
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
  // The note belongs to one gallery: choosing another one drops it.
  const [held, setHeld] = useState<{ galleryKey: string; note: Note }>();
  const note =
    held && held.galleryKey === gallery?.galleryKey ? held.note : undefined;
  // What was removed before a save cannot be undone after it.
  useEffect(() => {
    if (saving) setHeld(undefined);
  }, [saving]);
  // The pictures Undo or Discard can still bring back keep their address.
  const kept = new Set(
    [draft, saved]
      .flatMap((value) => value?.galleries ?? [])
      .flatMap((one) => one.pictures)
      .concat(note?.removed?.picture ?? [])
      .map((picture) => picture.pictureKey),
  );
  const urlOf = usePictureUrls(gallery?.pictures ?? [], kept, readPicture);
  /**
   * Nothing is edited while a save runs, by any way in: not every one of them
   * is stopped by the disabled fieldset.
   */
  const change = (next: WallpaperGalleries) => {
    if (!saving) onChange(next);
  };
  const choose = (key: string) => {
    if (key !== gallery?.galleryKey) setHeld(undefined);
    setChosen({
      key,
      at: draft.galleries.findIndex((one) => one.galleryKey === key),
    });
  };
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
          change({ ...draft, galleries: [...draft.galleries, made] });
          setHeld(undefined);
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
            sent={sent}
            urlOf={urlOf}
            note={note}
            onNoteChange={(next) =>
              setHeld(next && { galleryKey: gallery.galleryKey, note: next })
            }
            onChange={(next) =>
              change({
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
  const [sent, setSent] = useState<Sent>(NOTHING_SENT);
  const state = useDraft(
    () => features.loadWallpapers(),
    (wallpapers) => {
      setSent(NOTHING_SENT);
      return features.saveWallpapers(wallpapers, (pictureKey, value) =>
        setSent((before) => ({ ...before, [pictureKey]: value })),
      );
    },
  );
  const { applyToBoth, showProblem, clearProblem, saving } = state;
  // The removals that are on their way. One that ended during a save would
  // change the draft under it, and the old draft would stay, so a save starts
  // only when they are done.
  const removals = useRef<Promise<unknown>>(Promise.resolve());
  const save = () => removals.current.then(state.save);
  return (
    <FeaturePage
      path={["Wallpapers"]}
      title="Wallpapers"
      sentence="Galleries of pictures, and the devices that show them."
      state={{ ...state, save }}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        // Nothing is edited while a save is on its way.
        <fieldset disabled={saving} className="contents">
          <WallpapersView
            draft={draft}
            saved={state.saved}
            onChange={onChange}
            saving={saving}
            sent={sent}
            readPicture={features.readWallpaperPicture}
            onRemoveGallery={(galleryKey) => {
              // Acts at once: the save bar does not count it.
              clearProblem();
              const removal = features
                .removeWallpaperGallery(galleryKey)
                .then(
                  () =>
                    applyToBoth((value, saved) =>
                      withoutGallery(value, saved, galleryKey),
                    ),
                  showProblem,
                );
              removals.current = Promise.all([removals.current, removal]);
            }}
          />
        </fieldset>
      )}
    </FeaturePage>
  );
}
