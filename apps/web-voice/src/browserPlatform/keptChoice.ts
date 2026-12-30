/**
 * A choice that is kept in this browser. A key starts with `heem.web-app.`, so
 * that a reset clears it. It is read from the storage each time: another tab may
 * have had the web app since. A browser that blocks the storage forgets the
 * choice with the page.
 */
export function keptChoice<Choice extends string>(
  key: `heem.web-app.${string}`,
  choices: readonly Choice[],
) {
  let choice: Choice | undefined;
  let isStored = true;
  return {
    read(): Choice | undefined {
      if (!isStored) return choice;
      try {
        const kept = localStorage.getItem(key);
        choice = choices.find((one) => one === kept);
      } catch {
        isStored = false;
      }
      return choice;
    },
    keep(next: Choice | undefined) {
      choice = next;
      try {
        if (next) localStorage.setItem(key, next);
        else localStorage.removeItem(key);
        isStored = true;
      } catch (error) {
        isStored = false;
        console.warn(`web app: the choice ${key} is not kept`, error);
      }
    },
  };
}
