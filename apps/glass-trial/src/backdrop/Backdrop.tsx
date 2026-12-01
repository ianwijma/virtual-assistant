/**
 * Our own backdrop: the strong field of colour from the boards, drifting
 * slowly. Its own component so the canvas form can replace it.
 * Calmer in dark comes from the --backdrop-1/-2 tokens.
 */
export function Backdrop() {
  return (
    <div className="backdrop-field" aria-hidden="true">
      <i className="blob blob-a" />
      <i className="blob blob-b" />
      <i className="blob blob-c" />
    </div>
  );
}
