/**
 * What the typed words say about the word to type:
 * - `empty`: nothing typed yet.
 * - `typing`: still on the way, nothing is red.
 * - `right`: exactly the word. The danger button works.
 * - `wrong`: a whole word has been typed and it is not the word.
 */
export type WordCheck = "empty" | "typing" | "right" | "wrong";

/**
 * Checks what is typed against the word to type. The typed text must be
 * exactly the word: capitals and spaces count. A word counts as whole once
 * it is as long as the word to type; before that, what is typed is
 * "typing", so nothing is red while the person types.
 */
export function checkDangerWord(typed: string, word: string): WordCheck {
  if (typed === "") return "empty";
  if (typed === word) return "right";
  return typed.length >= word.length ? "wrong" : "typing";
}
