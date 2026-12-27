import { useEffect, useState } from "react";
import { keepTyped, keptTyped } from "./keptTyped";

/** `useState` for something typed: its value is kept for the tab. */
export function useTyped<T>(formName: string, initial: T) {
  const [value, setValue] = useState<T>(() => {
    const kept = keptTyped<T>(formName) ?? initial;
    // A field that may not be kept starts as it was at first.
    return typeof kept === "object" && kept !== null && !Array.isArray(kept)
      ? { ...initial, ...kept }
      : kept;
  });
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
 * Keeps what is typed in a page or a sheet for the tab, as long as it is open:
 * one that closes has saved or dropped it. The page starts from `keptTyped`.
 * Undefined: nothing is typed.
 */
export function useKeptWhileOpen(formName: string, typed: unknown) {
  const text = JSON.stringify(typed) as string | undefined;
  useEffect(() => {
    keepTyped(formName, text === undefined ? undefined : JSON.parse(text));
  }, [formName, text]);
  // Not run when the browser throws the page away.
  useEffect(() => () => keepTyped(formName, undefined), [formName]);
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
