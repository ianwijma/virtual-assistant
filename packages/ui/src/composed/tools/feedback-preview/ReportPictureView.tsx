/** What is known of a picture's file: not read yet, there, or not to be read. */
export type PictureFile = { src: string } | "failed" | undefined;

export type ReportPictureViewProps = {
  name: string;
  /** In pixels, so that nothing moves when the picture comes in. */
  width: number;
  height: number;
  file: PictureFile;
};

/** A picture of a report as it goes out: whole, never cropped. */
export function ReportPictureView({
  name,
  width,
  height,
  file,
}: ReportPictureViewProps) {
  if (file && file !== "failed") {
    return (
      <img
        src={file.src}
        alt={name}
        width={width}
        height={height}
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
      {file === "failed"
        ? `${name} cannot be shown. Remove it, or open the report again.`
        : `Reading ${name.toLowerCase()}…`}
    </div>
  );
}
