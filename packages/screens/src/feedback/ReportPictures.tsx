import { Plus, X } from "@heem/assets/icons";
import { Button, RoundButton } from "@heem/ui";
import { useRef, useState } from "react";
import { smallPicture } from "./smallPicture";

/** As many as the server takes with one report. */
const PICTURES_MAX = 4;

/** The pictures of a report with these added, as many as it takes. */
export const withAdded = (
  pictures: readonly string[],
  added: readonly string[],
): readonly string[] => [...pictures, ...added].slice(0, PICTURES_MAX);

export type ReportPicturesProps = {
  /** Each the base64 of a JPEG. */
  pictures: readonly string[];
  /**
   * New ones were picked, and are ready when the promise is. The caller adds
   * them then to the ones it has at that moment (`withAdded`), as this may be
   * gone by then. It never fails.
   */
  onAdd: (added: Promise<readonly string[]>) => void;
  onRemove: (index: number) => void;
  /** New ones are not ready yet. */
  preparing?: boolean;
  disabled?: boolean;
  /** Makes a file small enough. A test gives its own. */
  shrink?: (file: File) => Promise<string | undefined>;
};

/** The pictures of a report that is written, and the button to add one. */
export function ReportPictures({
  pictures,
  onAdd,
  onRemove,
  preparing,
  disabled,
  shrink = smallPicture,
}: ReportPicturesProps) {
  const picker = useRef<HTMLInputElement>(null);
  const [problem, setProblem] = useState("");
  const full = pictures.length >= PICTURES_MAX;
  // One can be removed while others are prepared.
  const countNow = useRef(0);
  countNow.current = pictures.length;

  const add = async (files: File[]) => {
    setProblem("");
    const adding = Promise.all(files.map(shrink)).then((read) =>
      read.filter((one) => one !== undefined),
    );
    onAdd(adding);
    const added = await adding;
    if (added.length < files.length) {
      setProblem("A picture could not be read, so it was not added.");
    } else if (countNow.current + added.length > PICTURES_MAX) {
      setProblem(`A report takes ${PICTURES_MAX} pictures.`);
    }
  };

  return (
    <div className="flex min-w-[0] flex-col items-start gap-2">
      {pictures.length > 0 ? (
        <ul
          aria-label="Pictures"
          className="m-[0] flex list-none flex-wrap gap-2 p-[0]"
        >
          {pictures.map((picture, index) => (
            <li
              // By place: the same picture may be there twice.
              key={index}
              className="relative"
            >
              <img
                src={`data:image/jpeg;base64,${picture}`}
                alt={`Attachment ${index + 1}`}
                className="block h-[112px] w-[112px] rounded-md bg-control object-cover"
              />
              {/* On a ground of its own: the picture may be of any colour. */}
              <span className="absolute top-1 right-1 flex rounded-full bg-surface-2">
                <RoundButton
                  size="small"
                  aria-label={`Remove picture ${index + 1}`}
                  disabled={disabled}
                  icon={<X />}
                  onClick={() => onRemove(index)}
                />
              </span>
            </li>
          ))}
        </ul>
      ) : null}
      <Button
        size="small"
        icon={<Plus />}
        disabled={disabled || full}
        waiting={preparing}
        onClick={() => picker.current?.click()}
      >
        Add a picture
      </Button>
      <input
        ref={picker}
        type="file"
        accept="image/*"
        multiple
        tabIndex={-1}
        aria-hidden="true"
        className="hidden"
        onChange={(event) => {
          const files = Array.from(event.target.files ?? []);
          event.target.value = "";
          if (files.length > 0) void add(files);
        }}
      />
      <p role="status" className="type-label m-[0] text-text-2 empty:hidden">
        {problem ||
          (pictures.length > 0
            ? "An admin can send your pictures to GitHub with the report."
            : "")}
      </p>
    </div>
  );
}
