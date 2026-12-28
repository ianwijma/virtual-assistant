import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";

/** A form of the open page with something in it that is not saved. */
export type UnsavedForm = {
  /** What it is called in the question, such as "The pasted code". */
  name?: string;
  /** The word on its own button, when that is not Save. */
  saveLabel?: string;
  isSaving: boolean;
  /**
   * Saves. A form that is empty as soon as it sends gives an answer: whether
   * the server took it. Any other is done when it is unsaved no more.
   */
  save: () => Promise<boolean> | undefined;
};

type TellFrame = (id: string, form: UnsavedForm | undefined) => void;

/** How a form tells the frame. None for a page that is not in the frame. */
export const UnsavedForms = createContext<TellFrame | undefined>(undefined);

/** Tells the frame of a form. Undefined: nothing in it is unsaved. */
export function useUnsavedForm(form: UnsavedForm | undefined) {
  const tell = useContext(UnsavedForms);
  const id = useId();
  const save = useRef<UnsavedForm["save"]>(undefined);
  save.current = form?.save;
  const isUnsaved = form !== undefined;
  const { name, saveLabel, isSaving = false } = form ?? {};
  useEffect(() => {
    if (!tell || !isUnsaved) return;
    tell(id, { name, saveLabel, isSaving, save: () => save.current?.() });
    return () => tell(id, undefined);
  }, [tell, id, isUnsaved, name, saveLabel, isSaving]);
}

/** The frame's side: the form that is unsaved now, and the way to tell. */
export function useFormOfPage() {
  const [forms, setForms] = useState<Record<string, UnsavedForm>>({});
  const tell = useCallback<TellFrame>((id, form) => {
    setForms(({ [id]: _, ...others }) =>
      form ? { ...others, [id]: form } : others,
    );
  }, []);
  return { form: Object.values(forms).at(-1), tell };
}

let isOnPurpose = false;

/** Loads a page without the browser's question about unsaved words. */
export function loadOnPurpose(load: () => void) {
  isOnPurpose = true;
  load();
}

/** The browser asks before a reload or a closed tab while something is unsaved. */
export function useAskBeforeUnload(isUnsaved: () => boolean) {
  const now = useRef(isUnsaved);
  now.current = isUnsaved;
  useEffect(() => {
    const ask = (event: BeforeUnloadEvent) => {
      if (!isOnPurpose && now.current()) event.preventDefault();
    };
    window.addEventListener("beforeunload", ask);
    return () => window.removeEventListener("beforeunload", ask);
  }, []);
}
