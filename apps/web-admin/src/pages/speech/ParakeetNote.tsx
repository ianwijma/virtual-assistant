import { Link } from "@heem/ui";

/** Under the speech to text choice, while Parakeet is chosen: what it does and what it needs. */
export function ParakeetNote() {
  return (
    <span className="type-caption text-text-2">
      A larger model that writes down what you say to an assistant. Nothing
      leaves this server. It is a download of 488 MB, and it uses about 1.2 GB
      of memory. Until it is ready, Moonshine writes it down. By{" "}
      <Link
        href="https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3"
        target="_blank"
        rel="noopener noreferrer"
      >
        NVIDIA
      </Link>
      , licence CC-BY-4.0.
    </span>
  );
}
