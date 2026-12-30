import { sounds } from "@heem/assets/sounds";

let player: HTMLAudioElement | undefined;

/**
 * Plays the sound of a notification, unless that of an earlier one is still
 * heard. A browser that wants a touch before it plays stays silent.
 */
export async function playNotificationSound() {
  player ??= new Audio(sounds.notification);
  if (!player.paused) return;
  try {
    await player.play();
  } catch {
    // Its card still shows.
  }
}
