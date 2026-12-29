// The update screen of the launcher, in one column: the two versions, what
// changed in every release between them, and at the bottom the upgrade.

import type { AppUpdateApi, AppUpdateStatus } from "@heem/app-frame/platform";
import { Banner, Button, olderVersion } from "@heem/ui";

const upToDate = "Heem is up to date.";

/** What a screen reader hears when the state changes. The bytes are not read out. */
const spokenWords: Partial<Record<AppUpdateStatus["upgrade"]["kind"], string>> =
  {
    downloading: "Downloading",
    waitingForPassword: "Waiting for your password",
    installing: "Installing",
    restarting: "Heem starts again",
  };

const releaseDay = (publishedAt: string) =>
  new Date(publishedAt).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
  });

const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);

const isServerBehind = (
  status: AppUpdateStatus,
  serverVersion: string | undefined,
) =>
  !!status.offered &&
  !!serverVersion &&
  olderVersion(status.offered.version, serverVersion) === "server";

/** The word of the button at the bottom, where the screen has one. */
export function updateButtonWords(
  status: AppUpdateStatus,
  serverVersion: string | undefined,
): string | undefined {
  if (!status.offered) return undefined;
  if (status.upgrade.kind === "failed") return "Try again";
  if (status.upgrade.kind !== "none") return undefined;
  return isServerBehind(status, serverVersion) ? "Upgrade anyway" : "Upgrade";
}

/**
 * What Enter in the search line does. Nothing while the home server is older:
 * that upgrade carries a risk, so it takes the button itself.
 */
export function updateEnterWords(
  status: AppUpdateStatus,
  serverVersion: string | undefined,
): string | undefined {
  return isServerBehind(status, serverVersion)
    ? undefined
    : updateButtonWords(status, serverVersion);
}

function VersionStep({ label, version }: { label: string; version: string }) {
  return (
    <div className="flex flex-col items-center">
      <span className="type-label text-text-2">{label}</span>
      <span className="type-title whitespace-nowrap text-text">{version}</span>
    </div>
  );
}

export function UpdateView({
  api,
  status,
  serverVersion,
  onActed,
}: {
  api: AppUpdateApi;
  status: AppUpdateStatus;
  /** What the home server said it runs, when it did. */
  serverVersion?: string;
  /** A button was pressed: it may be gone, so the keyboard is placed again. */
  onActed: () => void;
}) {
  const { offered, upgrade } = status;
  const isIdle = upgrade.kind === "none" || upgrade.kind === "failed";
  const isServerOlder = isServerBehind(status, serverVersion);
  const act = (command: Promise<void>) => {
    command.catch((error) => console.warn("launcher: app update", error));
    onActed();
  };
  const isUpToDate = !offered && upgrade.kind === "none";

  let bottom = null;
  if (upgrade.kind === "downloading") {
    const share = upgrade.totalBytes
      ? Math.min(1, upgrade.receivedBytes / upgrade.totalBytes)
      : 0;
    const words = `Downloading, ${megabytes(upgrade.receivedBytes)} of ${megabytes(upgrade.totalBytes)} MB`;
    bottom = (
      <div className="flex items-center gap-3">
        <div className="flex min-w-[0] flex-1 flex-col gap-2">
          <span className="type-label text-text">{words}</span>
          <div
            role="progressbar"
            aria-label="Download"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(share * 100)}
            aria-valuetext={words}
            className="h-2 w-full overflow-hidden rounded-full bg-text/10"
          >
            <div
              className="h-full rounded-full bg-accent transition-[width] duration-fast ease-standard motion-reduce:transition-none in-[.reduced-motion]:transition-none"
              style={{ width: `${share * 100}%` }}
            />
          </div>
        </div>
        <Button kind="quiet" onClick={() => act(api.cancelUpgrade())}>
          Cancel
        </Button>
      </div>
    );
  } else if (!isIdle) {
    bottom = (
      <span className="type-label py-2 text-center text-text">
        {spokenWords[upgrade.kind]}
      </span>
    );
  } else if (offered) {
    bottom = (
      <>
        {isServerOlder ? (
          <span className="type-label text-center text-danger">
            Your home server runs {serverVersion}. Update it too.
          </span>
        ) : null}
        <Button
          kind={isServerOlder ? "warning" : "primary"}
          block
          data-update-enter={isServerOlder ? undefined : ""}
          onClick={() => act(api.startUpgrade(offered.version))}
        >
          {updateButtonWords(status, serverVersion)}
        </Button>
      </>
    );
  }

  return (
    <div className="flex min-h-[0] flex-1 flex-col">
      <p className="sr-only" aria-live="polite">
        {isUpToDate ? upToDate : spokenWords[upgrade.kind]}
      </p>
      {upgrade.kind === "failed" ? (
        <Banner kind="error" className="flex-none">
          The update was not installed. Heem still works as before.
        </Banner>
      ) : null}
      {offered ? (
        <>
          <div className="flex flex-none items-end justify-center gap-4 border-line border-b border-solid py-3">
            <VersionStep label="Now" version={status.installedVersion} />
            <span aria-hidden="true" className="type-title text-text-2">
              →
            </span>
            <VersionStep label="New" version={offered.version} />
          </div>
          {/* The last lines fade: there is room under them to scroll clear. */}
          <div
            data-update-changes=""
            className="flex min-h-[0] flex-1 flex-col gap-4 overflow-y-auto px-4 pt-3 pb-[var(--s-12)] [mask-image:linear-gradient(black_calc(100%-var(--s-12)),transparent)]"
          >
            {offered.releases
              // One whose changes are all in an earlier one has nothing to say.
              .filter((release) => release.changes.length > 0)
              .map((release) => (
                <section key={release.version} className="flex flex-col gap-2">
                  <h2 className="m-[0] flex items-baseline gap-3">
                    <span className="type-heading text-text">
                      {release.version}
                    </span>
                    <span className="type-label text-text-2">
                      {releaseDay(release.publishedAt)}
                    </span>
                  </h2>
                  <ul className="type-body m-[0] flex list-disc flex-col gap-1 pl-[18px] text-text">
                    {release.changes.map((change) => (
                      <li key={change}>{change}</li>
                    ))}
                  </ul>
                </section>
              ))}
          </div>
        </>
      ) : (
        <div className="type-body flex flex-1 items-center justify-center px-4 text-text-2">
          {isUpToDate ? upToDate : null}
        </div>
      )}
      {bottom ? (
        <div className="flex flex-none flex-col gap-2 border-line border-t border-solid p-3">
          {bottom}
        </div>
      ) : null}
    </div>
  );
}
