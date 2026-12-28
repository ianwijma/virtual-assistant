import { useState } from "react";

/** What is known of a picture's file: not read yet, there, or not to be read. */
export type PictureFile = { src: string } | "failed" | undefined;

export type ReportPictureViewProps = {
  name: string;
  /** In pixels, so that nothing moves when the picture comes in. */
  width: number;
  height: number;
  file: PictureFile;
  /** The picture is drawn: it can be seen. */
  onDrawn?: () => void;
};

/** A picture of a report as it goes out: whole, never cropped. */
export function ReportPictureView({
  name,
  width,
  height,
  file,
  onDrawn,
}: ReportPictureViewProps) {
  // The bytes came, but the browser cannot draw them.
  const [isBroken, setBroken] = useState(false);
  const failed = file === "failed" || isBroken;
  if (file && file !== "failed" && !isBroken) {
    return (
      <img
        src={file.src}
        alt={name}
        width={width}
        height={height}
        onLoad={onDrawn}
        onError={() => setBroken(true)}
        className="block h-auto max-w-full rounded-md border border-line border-solid"
      />
    );
  }
  return (
    <div
      role="status"
      style={{ aspectRatio: `${width} / ${height}`, width }}
      className="type-label grid max-w-full place-items-center rounded-md bg-control p-3 text-text-2"
    >
      {failed
        ? `${name} cannot be shown. Remove it, or open the report again.`
        : `Reading ${name.toLowerCase()}…`}
    </div>
  );
}
