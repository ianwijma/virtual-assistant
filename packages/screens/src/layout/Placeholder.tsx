/**
 * A plain slot for an area another thread builds (the assistant, the chat and
 * the others). It shows the area's name only. It is not a screen.
 */
export function Placeholder({ name }: { name: string }) {
  return (
    <div className="flex min-h-[calc(var(--s-16)*3)] items-center justify-center p-6 type-heading text-text-2">
      {name}
    </div>
  );
}
