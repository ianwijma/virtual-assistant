// The words of the row "For an admin" and of its sheet. The words of the
// section behind it are in packages/screens/src/danger/words.ts.

export const adminWords = {
  row: "For an admin",
  sheetTitle: "For an admin",
  confirm: "Confirm",
  mustConfirm:
    "An admin must confirm. We send a code to every admin of this household.",
  codeSent: "A code was sent to every admin. Enter it here.",
  confirmAgainNothingSaved: "An admin has to confirm again. Nothing was saved.",
  wrong: "That is not an admin's code.",
  too_many_tries: "Too many wrong codes. Try again later.",
  unreachable: "Home cannot be reached. Try again.",
};

/** `device` is "tablet" or "phone" (decision 2185). */
export const couldNotLeaveWords = (device: string) =>
  `The ${device} could not leave kiosk mode. Try again.`;
