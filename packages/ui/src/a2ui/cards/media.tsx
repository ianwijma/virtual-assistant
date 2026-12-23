// The pictures, video and sound of a composed card. They load only from
// `http` and `https`, checked here each time, as a bound address can change.

import { useId, useState } from "react";
import { cx } from "../../core/shared/hooks";
import { heemContentAttribute } from "../catalog";
import { plainText, type ViewProps } from "./drawing";
import { mediaAddress } from "./webAddress";

/** What a picture shows, in words, in place of one that does not load. */
function InWords({ children }: { children: string }) {
  return children ? (
    <p className="type-label m-[0] text-text-2 [overflow-wrap:anywhere]">
      {children}
    </p>
  ) : null;
}

const pictureSizes: Record<string, string> = {
  icon: "size-icon flex-none",
  avatar: "size-(--s-12) flex-none rounded-full",
  smallFeature: "size-(--s-16) flex-none rounded-md",
  mediumFeature: "max-h-[calc(var(--s-16)*3)] w-full rounded-md",
  largeFeature: "w-full rounded-md",
  header: "max-h-[calc(var(--s-16)*2)] w-full rounded-md",
};

const pictureFits: Record<string, string> = {
  contain: "object-contain",
  cover: "object-cover",
  fill: "object-fill",
  none: "object-none",
  scaleDown: "object-scale-down",
};

type ImageValues = {
  url?: unknown;
  description?: unknown;
  fit?: string;
  variant?: string;
};

export function ImageView({ props, accessibilityRef }: ViewProps<ImageValues>) {
  const address = mediaAddress(props.url);
  const [failed, setFailed] = useState<string>();
  const description = plainText(props.description);
  if (!address || failed === address) return <InWords>{description}</InWords>;
  return (
    <img
      ref={accessibilityRef}
      src={address}
      alt={description}
      // The other side is not told where the picture is shown.
      referrerPolicy="no-referrer"
      decoding="async"
      onError={() => setFailed(address)}
      className={cx(
        "block min-w-[0]",
        pictureSizes[props.variant ?? "mediumFeature"],
        pictureFits[props.fit ?? "cover"],
      )}
    />
  );
}

export function VideoView({
  props,
  accessibilityRef,
}: ViewProps<{ url?: unknown; posterUrl?: unknown }>) {
  const address = mediaAddress(props.url);
  if (!address) return null;
  return (
    <video
      ref={accessibilityRef}
      aria-label="Video"
      controls
      playsInline
      preload="metadata"
      src={address}
      poster={mediaAddress(props.posterUrl)}
      className="block w-full min-w-[0] rounded-md"
      {...{ [heemContentAttribute]: "" }}
    />
  );
}

export function AudioPlayerView({
  props,
  accessibilityRef,
}: ViewProps<{ url?: unknown; description?: unknown }>) {
  const id = useId();
  const address = mediaAddress(props.url);
  const description = plainText(props.description);
  if (!address) return <InWords>{description}</InWords>;
  return (
    <div className="flex w-full min-w-[0] flex-col gap-1">
      {description ? (
        <span id={id} className="type-label text-text-2">
          {description}
        </span>
      ) : null}
      <audio
        ref={accessibilityRef}
        aria-label={description ? undefined : "Sound"}
        aria-labelledby={description ? id : undefined}
        controls
        preload="metadata"
        src={address}
        className="block w-full"
        {...{ [heemContentAttribute]: "" }}
      />
    </div>
  );
}
