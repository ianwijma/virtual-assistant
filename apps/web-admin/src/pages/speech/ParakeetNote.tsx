import type { ParakeetState } from "@heem/bridge";
import { Link } from "@heem/ui";

/** Under the speech to text choice, while Parakeet is chosen: what it does, what it needs, and why it does not work. */
export function ParakeetNote(props: {
  /** None until the choice is saved. */
  state?: ParakeetState;
}) {
  return (
    <>
      <span className="type-caption text-text-2">
        A larger model that writes down what you say to an assistant. Nothing
        leaves this server. The download is 488 MB. It takes 656 MB on the disk,
        and 1.15 GB for a moment while it is unpacked. It needs 1.5 GB of free
        memory. Until it is ready, Moonshine writes it down. By{" "}
        <Link
          href="https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3"
          target="_blank"
          rel="noopener noreferrer"
        >
          NVIDIA
        </Link>
        , licence CC-BY-4.0.
      </span>
      {props.state?.type === "failed" ? (
        <span className="type-caption text-danger">
          {props.state.reason} Moonshine writes down what you say.
        </span>
      ) : null}
    </>
  );
}
