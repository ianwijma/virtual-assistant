import { Check } from "@heem/assets/icons";
import type { ModelState } from "@heem/bridge";
import { Banner, Bar, Link, Surface } from "@heem/ui";
import type { ReactNode } from "react";
import { downloadProblem } from "./modelStates";

/** The line about the models whose download failed; nothing when none did. */
export function DownloadFailure(props: {
  models: ModelState[];
  /** A button at the end, such as Retry. */
  action?: ReactNode;
}) {
  const failed = props.models.flatMap((one) =>
    one.stage.type === "failed"
      ? [{ name: one.display_name, reason: one.stage.reason }]
      : [],
  );
  if (failed.length === 0) return null;
  const problem = downloadProblem(
    failed.map((one) => one.name),
    failed.map((one) => one.reason),
  );
  return (
    <Banner kind="error" action={props.action}>
      <span className="[overflow-wrap:anywhere]">
        {problem.heading ? <strong>{problem.heading} </strong> : null}
        {problem.sentence}
      </span>
    </Banner>
  );
}

/** "public-domain" is shown as words; a standard licence id as it is. */
export function licenceLabel(licenceName: string): string {
  return licenceName === "public-domain" ? "Public domain" : licenceName;
}

/** A size in decimal units: kilobytes below 1 MB, megabytes, gigabytes from 1000 MB. */
export function formatSize(byteCount: number): string {
  const kilobytes = Math.round(byteCount / 1_000);
  if (kilobytes < 1000) return `${Math.max(1, kilobytes)} kB`;
  const megabytes = byteCount / 1_000_000;
  if (megabytes >= 1000) return `${(megabytes / 1000).toFixed(1)} GB`;
  return `${Math.round(megabytes)} MB`;
}

/** How far all the models are, 0 to 100: each model counts by its size. */
export function overallPercent(models: ModelState[]): number {
  const total = models.reduce((sum, one) => sum + one.byte_count, 0);
  if (total === 0) return 0;
  const done = models.reduce((sum, one) => {
    if (one.stage.type === "installed") return sum + one.byte_count;
    if (one.stage.type === "downloading") {
      return sum + (one.byte_count * one.stage.percent) / 100;
    }
    return sum;
  }, 0);
  return Math.floor((done / total) * 100);
}

function ModelRow(props: { model: ModelState; showProgress: boolean }) {
  const { model, showProgress } = props;
  const { stage } = model;
  return (
    <li className="flex flex-col gap-2 px-pad py-3">
      <div className="flex items-start gap-3">
        <span className="flex min-w-[0] flex-1 flex-col">
          <span className="type-body-strong">{model.display_name}</span>
          <span className="type-label text-text-2">
            {licenceLabel(model.licence_name)} · by{" "}
            <Link
              className="whitespace-normal!"
              href={model.publisher_link}
              target="_blank"
              rel="noopener noreferrer"
            >
              {model.publisher_name}
            </Link>
          </span>
        </span>
        <span className="type-label flex items-center gap-1 whitespace-nowrap text-text-2">
          {stage.type === "installed" ? (
            <>
              <Check aria-hidden="true" />
              <span>Done ·</span>
            </>
          ) : stage.type === "failed" ? (
            <span className="text-danger">Failed ·</span>
          ) : null}
          {formatSize(model.byte_count)}
        </span>
      </div>
      {showProgress && stage.type !== "installed" ? (
        <Bar
          thin
          label={`Download of ${model.display_name}`}
          value={stage.type === "downloading" ? stage.percent : 0}
        />
      ) : null}
    </li>
  );
}

/**
 * One row per speech model: its name, its licence, "by <publisher>" with a
 * link, its size, and its progress once a download is under way. The set-up
 * speech step shows it; the Speech page can show the same rows.
 */
export function ModelRows(props: {
  models: ModelState[];
  /** A download is under way or has stopped: the rows of models not in place get a bar. */
  showProgress?: boolean;
  className?: string;
}) {
  return (
    <Surface className={props.className}>
      <ul
        aria-label="Speech models"
        className="m-[0] flex list-none flex-col overflow-hidden rounded-[inherit] p-[0] [&>*+*]:border-line [&>*+*]:border-t [&>*+*]:border-solid"
      >
        {props.models.map((model) => (
          <ModelRow
            key={model.model_key}
            model={model}
            showProgress={props.showProgress ?? false}
          />
        ))}
      </ul>
    </Surface>
  );
}
