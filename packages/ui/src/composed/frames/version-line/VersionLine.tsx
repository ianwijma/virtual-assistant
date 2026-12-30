import { cx } from "../../../core/shared/hooks";
import { olderVersion } from "./olderVersion";

/** The version of this app, and that of the server once it is known. */
export type HeemVersions = {
  appVersion: string;
  serverVersion?: string;
  /** A web app that is whole in its browser says so in its settings. */
  opensWithoutHome?: boolean;
};

export type VersionLineProps = HeemVersions & {
  /**
   * Left out, a small block at the foot of a menu. `line`: one line, for a bar.
   * `rail`: only the numbers, in two short lines, under a rail of icons.
   */
  form?: "line" | "rail";
  className?: string;
};

/**
 * The version at the foot of a menu. The app and the server are updated
 * together, so when they differ both are named, and which one is behind.
 */
export function VersionLine({
  appVersion,
  serverVersion,
  opensWithoutHome = false,
  form,
  className,
}: VersionLineProps) {
  const differs = serverVersion !== undefined && serverVersion !== appVersion;
  const older = differs ? olderVersion(appVersion, serverVersion) : undefined;
  const words = differs
    ? `App ${appVersion}, server ${serverVersion}`
    : `Heem ${appVersion}`;
  if (form === "line") {
    return (
      <span
        title={words}
        className={cx(
          "type-label whitespace-nowrap",
          differs ? "text-warning" : "text-text-2",
          className,
        )}
      >
        {older ? `${words}: update the ${older}` : words}
      </span>
    );
  }
  if (form === "rail") {
    return (
      <span
        role="note"
        aria-label={words}
        title={words}
        className={cx(
          "flex flex-none flex-col items-center type-caption tracking-[0]! [font-weight:400]!",
          differs ? "text-warning" : "text-text-2",
          className,
        )}
      >
        {appVersion.split("-").map((part) => (
          <span key={part}>{part}</span>
        ))}
      </span>
    );
  }
  return (
    <div
      className={cx(
        "flex flex-none flex-col px-2 type-label select-text text-text-2",
        className,
      )}
    >
      {differs ? (
        <>
          <span>App {appVersion}</span>
          <span>Server {serverVersion}</span>
          {older ? (
            <span className="text-warning">Update the {older}</span>
          ) : null}
        </>
      ) : (
        <span>{words}</span>
      )}
      {opensWithoutHome ? <span>Opens without home</span> : null}
    </div>
  );
}
