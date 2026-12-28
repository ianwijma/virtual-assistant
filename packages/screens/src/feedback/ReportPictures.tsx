import { Plus, X } from "@heem/assets/icons";
import { Button, RoundButton } from "@heem/ui";
import { useRef, useState } from "react";
import { smallPicture } from "./smallPicture";

/** As many as the server takes with one report. */
const PICTURES_MAX = 4;

export type ReportPicturesProps = {
  /** Each the base64 of a JPEG. */
  pictures: readonly string[];
  onChange: (pictures: string[]) => void;
  disabled?: boolean;
  /** Makes a file small enough. A test gives its own. */
  shrink?: (file: File) => Promise<string | undefined>;
};

/** The pictures of a report that is written, and the button to add one. */
export function ReportPictures({
  pictures,
  onChange,
  disabled,
  shrink = smallPicture,
}: ReportPicturesProps) {
  const picker = useRef<HTMLInputElement>(null);
  const [reading, setReading] = useState(false);
  const [problem, setProblem] = useState("");
  const full = pictures.length >= PICTURES_MAX;

  const add = async (files: File[]) => {
    setReading(true);
    setProblem("");
    const read = await Promise.all(files.map(shrink));
    const added = read.filter((one) => one !== undefined);
    const next = [...pictures, ...added];
    setReading(false);
    if (added.length < files.length) {
      setProblem("A picture could not be read, so it was not added.");
    } else if (next.length > PICTURES_MAX) {
      setProblem(`A report takes ${PICTURES_MAX} pictures.`);
    }
    onChange(next.slice(0, PICTURES_MAX));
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
                  onClick={() =>
                    onChange(pictures.filter((_, other) => other !== index))
                  }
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
        waiting={reading}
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
