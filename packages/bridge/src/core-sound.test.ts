import { expect, test, vi } from "vitest";
import {
  coreSoundOf,
  type SoundingCore,
  soundRequests,
  type ToSpeaker,
} from "./core-sound";

/** Ports hand their messages over later. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));

test("the worklet's port joins the speaker and the microphone with the core", async () => {
  let speaker: ((what: ToSpeaker) => void) | undefined;
  const core = {
    setSpeaker: (next) => {
      speaker = next;
    },
    speechHeard: vi.fn(),
    setListening: vi.fn(),
    microphoneFrame: vi.fn(),
    microphoneQuiet: vi.fn(),
    startTake: vi.fn(),
    endRecording: vi.fn(),
  } satisfies SoundingCore;
  const onRequest = soundRequests(core);
  // What the page posts reaches the worker as it is.
  const page = coreSoundOf({ postMessage: onRequest } as unknown as Worker);

  const { port1: worklet, port2 } = new MessageChannel();
  const played: unknown[] = [];
  worklet.onmessage = ({ data }) => played.push(data);
  page.join(port2);
  speaker?.(1);
  speaker?.(new Uint8Array([1, 2]));
  page.listen(1);
  worklet.postMessage({ listening: 1 });
  worklet.postMessage(new Uint8Array([3, 4]).buffer);
  worklet.postMessage({ round: 1, heardSamples: 480 });
  await settle();
  expect(played).toEqual([1, new Uint8Array([1, 2])]);
  expect(core.microphoneFrame).toHaveBeenCalledWith(new Uint8Array([3, 4]));
  expect(core.speechHeard).toHaveBeenCalledWith(1, 480);

  // Still on its way when the person muted, and also when they unmute at once.
  core.microphoneFrame.mockClear();
  worklet.postMessage(new Uint8Array([5]).buffer);
  page.listen(undefined);
  page.listen(2, "wake_word");
  await settle();
  expect(core.microphoneFrame).not.toHaveBeenCalled();
  expect(core.setListening.mock.calls).toEqual([
    [true, false],
    [false, false],
    [true, true],
  ]);
  worklet.postMessage({ listening: 2 });
  worklet.postMessage(new Uint8Array([6]).buffer);
  await settle();
  expect(core.microphoneFrame).toHaveBeenCalledOnce();

  // A frame of before a recording belongs to no take, and one of a recording
  // to nothing after it.
  core.microphoneFrame.mockClear();
  worklet.postMessage(new Uint8Array([7]).buffer);
  page.startTake(3, "wake_word");
  await settle();
  expect(core.startTake).toHaveBeenCalledWith(3, true);
  expect(core.microphoneFrame).not.toHaveBeenCalled();
  worklet.postMessage({ listening: 3 });
  worklet.postMessage(new Uint8Array([8]).buffer);
  await settle();
  expect(core.microphoneFrame).toHaveBeenCalledOnce();
  worklet.postMessage(new Uint8Array([9]).buffer);
  page.endRecording();
  page.listen(4);
  await settle();
  expect(core.endRecording).toHaveBeenCalledOnce();
  expect(core.microphoneFrame).toHaveBeenCalledOnce();

  // A message for somebody else changes nothing.
  onRequest({ workerState: 1 });
  expect(speaker).toBeDefined();

  page.microphoneQuiet();
  expect(core.microphoneQuiet).toHaveBeenCalledOnce();
  page.leave();
  expect(speaker).toBeUndefined();
  worklet.close();
});
