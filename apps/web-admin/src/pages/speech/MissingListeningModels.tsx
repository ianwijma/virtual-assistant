import type { ModelState } from "@heem/bridge";
import { Bar, Button, Chip } from "@heem/ui";
import { DownloadFailure, overallPercent } from "../../models/ModelRows";

/**
 * On the speech to text row, while a model that has no row of its own is not
 * on the server: "Missing" with Download, the progress, or what went wrong
 * with Retry. Nothing when all are in place.
 */
export function MissingListeningModels(props: {
  /** Every model; the voices are left to the voice selector. */
  models: readonly ModelState[];
  /** A download run is going, of these models or of another one. */
  running: boolean;
  requesting: boolean;
  onDownload: () => void;
}) {
  const models = props.models.filter((one) => one.model_kind !== "voice");
  if (models.every((one) => one.stage.type === "installed")) return null;
  const downloading = models.some((one) => one.stage.type === "downloading");
  const failed = models.some((one) => one.stage.type === "failed");
  const percent = overallPercent(models);
  return (
    <div className="flex min-w-[0] flex-col gap-2">
      <div className="flex min-w-[0] flex-wrap items-center gap-3">
        <Chip kind="warning">Missing</Chip>
        {downloading ? (
          <span className="type-label text-text-2 tabular-nums">
            Downloading {percent}%
          </span>
        ) : (
          <Button
            kind="primary"
            size="small"
            waiting={props.requesting}
            // A run takes no second request: Retry waits for its end.
            disabled={props.running}
            onClick={props.onDownload}
          >
            {failed ? "Retry" : "Download"}
          </Button>
        )}
      </div>
      {downloading ? (
        <Bar thin label="Download of the listening models" value={percent} />
      ) : (
        <DownloadFailure models={models} />
      )}
    </div>
  );
}
