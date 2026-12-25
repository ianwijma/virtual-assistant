import { useEffect, useState } from "react";
import { keepTyped, keptTyped } from "./keptTyped";

/** `useState` for something typed: its value is kept for the tab. */
export function useTyped<T>(formName: string, initial: T) {
  const [value, setValue] = useState<T>(
    () => keptTyped<T>(formName) ?? initial,
  );
  const [untouched] = useState(() => JSON.stringify(initial));
  useEffect(() => {
    keepTyped(
      formName,
      JSON.stringify(value) === untouched ? undefined : value,
    );
  }, [formName, value, untouched]);
  return [value, setValue] as const;
}

/**
 * `useState` for a password or a key. It is never kept: only that one was
 * typed is, so the form can ask for it again (`typeAgain`) after the browser
 * loaded the page again.
 */
export function useTypedSecret(formName: string) {
  const [secret, setSecret] = useState("");
  const [lost, setLost] = useState(() => keptTyped(formName) === true);
  useEffect(() => {
    if (secret !== "") {
      keepTyped(formName, true);
      setLost(false);
    } else if (!lost) keepTyped(formName, undefined);
  }, [formName, secret, lost]);
  return { secret, setSecret, typeAgain: lost && secret === "" };
}
