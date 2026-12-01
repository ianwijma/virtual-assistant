// URLs of our own sounds: plain tones, replaced later.
import alarm from "../sounds/alarm.wav?url";
import listening from "../sounds/listening.wav?url";
import notification from "../sounds/notification.wav?url";

export const sounds = {
  /** A notification. On unless switched off. */
  notification,
  /** An alarm or a timer ringing. Always rings. */
  alarm,
  /** The tone when an assistant starts to listen. Off unless switched on. */
  listening,
};
