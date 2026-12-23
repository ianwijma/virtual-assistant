import { createContext, type ReactNode, useContext } from "react";

/**
 * What an app gives the cards an assistant composes: the data they show and
 * what they can do outside themselves. A card reaches nothing of the app but
 * this. What an app leaves out does nothing.
 */
export type CardHostParts = {
  /**
   * Opens a page in the browser. It is called only for a press, and only with
   * an `http` or `https` address.
   */
  openUrl?: (address: string) => void;
  /** A kept email, drawn by the app with its text and its actions. */
  emailCard?: (emailId: string) => ReactNode;
};

const CardHostContext = createContext<CardHostParts>({});

/** Put around the screens that show cards. */
export function CardHost({
  parts,
  children,
}: {
  parts: CardHostParts;
  children: ReactNode;
}) {
  return (
    <CardHostContext.Provider value={parts}>
      {children}
    </CardHostContext.Provider>
  );
}

/** What the app around this card offers. */
export function useCardHost(): CardHostParts {
  return useContext(CardHostContext);
}
