/**
 * What the typed words say about the word to type:
 * - `empty`: nothing typed yet.
 * - `typing`: still on the way, nothing is red.
 * - `right`: the word, in any capitals. The danger button works.
 * - `wrong`: a whole word has been typed and it is not the word.
 */
export type WordCheck = "empty" | "typing" | "right" | "wrong";

/**
 * Checks what is typed against the word to type. A capital does not
 * matter: "reset" and "RESET" are the word "Reset". The approved page does
 * not draw spaces at the ends, so the typed text is used as it is there
 * (open question 57). A word counts as whole once it is as long as the
 * word to type; before that, what is typed is "typing", so nothing is red
 * while the person types.
 */
export function checkDangerWord(typed: string, word: string): WordCheck {
  if (typed === "") return "empty";
  if (typed.toLowerCase() === word.toLowerCase()) return "right";
  return typed.length >= word.length ? "wrong" : "typing";
}
