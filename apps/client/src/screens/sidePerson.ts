import type { SideBarPerson } from "@heem/ui";
import type { usePeople } from "./usePeople";

const accents = [
  "tide",
  "ember",
  "aurora",
  "moss",
  "blossom",
  "cherry",
  "graphite",
] as const;

/** The signed-in person as the foot of a side bar shows them. */
export function sidePersonOf(
  me: ReturnType<typeof usePeople>[number] | undefined,
): SideBarPerson {
  const name = me?.name ?? "";
  return {
    name,
    initial: name.trim().slice(0, 1).toUpperCase(),
    accent: accents.find((accent) => accent === me?.accent) ?? "tide",
    photo: me?.photoUrl,
  };
}
