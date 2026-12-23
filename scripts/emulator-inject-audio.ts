/// <reference types="node" />
// Feeds an Android emulator's microphone through the emulator's own gRPC
// `injectAudio` call (start the emulator with `-grpc <port>`). No host audio
// device is needed. It sends silence, and plays a 16-bit mono WAV file each
// time the trigger file appears (it removes the file afterwards). Keeping the
// microphone fed from before the app listens is what makes the emulator
// deliver the clip reliably. When the trigger file holds the path of another
// WAV, that clip is played in place of the first one.
//
//   bun scripts/emulator-inject-audio.ts <wav> <grpc-port> <trigger-file>
import { existsSync, readFileSync, unlinkSync } from "node:fs";
import { connect } from "node:http2";

const [wavPath, portText, triggerFile] = process.argv.slice(2);
if (!wavPath || !portText || !triggerFile) {
  throw new Error(
    "usage: emulator-inject-audio.ts <wav> <grpc-port> <trigger-file>",
  );
}

/** The sample rate and the PCM bytes of a 16-bit mono WAV. */
function readWav(path: string) {
  const wav = readFileSync(path);
  let rate = 16000;
  let at = 12;
  while (at + 8 <= wav.length) {
    const id = wav.toString("ascii", at, at + 4);
    const size = wav.readUInt32LE(at + 4);
    if (id === "fmt ") rate = wav.readUInt32LE(at + 12);
    if (id === "data")
      return { rate, pcm: wav.subarray(at + 8, at + 8 + size) };
    at += 8 + size + (size % 2);
  }
  throw new Error("no data chunk in the WAV");
}

const varint = (value: number) => {
  const bytes: number[] = [];
  let rest = value;
  while (rest > 127) {
    bytes.push((rest & 127) | 128);
    rest = Math.floor(rest / 128);
  }
  bytes.push(rest);
  return Buffer.from(bytes);
};
const field = (number: number, wire: number, payload: Buffer) =>
  Buffer.concat([varint((number << 3) | wire), payload]);

/** One gRPC message holding an AudioPacket: mono, signed 16-bit. */
function packet(rate: number, pcm: Buffer) {
  const format = Buffer.concat([
    field(1, 0, varint(rate)), // samplingRate
    field(3, 0, varint(1)), // AUD_FMT_S16 (channels: mono is 0, left out)
  ]);
  const body = Buffer.concat([
    field(1, 2, Buffer.concat([varint(format.length), format])),
    field(3, 2, Buffer.concat([varint(pcm.length), pcm])),
  ]);
  const frame = Buffer.alloc(5);
  frame.writeUInt32BE(body.length, 1);
  return Buffer.concat([frame, body]);
}

const { rate, pcm } = readWav(wavPath);
const chunkMs = 100;
const chunkBytes = (rate * 2 * chunkMs) / 1000;
// INJECT_FAINT_NOISE=<steps>: the quiet between clips is a noise of that many
// steps up and down (16 is about -71 dBFS, far under the -50 dBFS that counts
// as speech), not exact zeros. The app opens a microphone again that gives only
// zeros (a fault of the emulator), and a clip played during that is lost; a
// real microphone never gives exact zeros either. One step is not enough: the
// emulator's own gain rounds it back to zero.
const silence = Buffer.alloc(chunkBytes);
const noiseSteps = Number(process.env.INJECT_FAINT_NOISE ?? 0);
if (noiseSteps > 0)
  for (let at = 0; at < chunkBytes; at += 2)
    silence.writeInt16LE(
      Math.floor(Math.random() * (2 * noiseSteps + 1)) - noiseSteps,
      at,
    );
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const client = connect(`http://127.0.0.1:${portText}`);
client.on("error", (error) => {
  console.error(`[inject] ${error.message}`);
  process.exit(1);
});
const call = client.request({
  ":method": "POST",
  ":path": "/android.emulation.control.EmulatorController/injectAudio",
  "content-type": "application/grpc",
  te: "trailers",
});
let status = "";
call.on("response", (headers) => {
  if (headers[":status"] !== 200)
    console.error(`[inject] http ${headers[":status"]}`);
});
call.on("trailers", (trailers) => {
  status = `${trailers["grpc-status"]} ${trailers["grpc-message"] ?? ""}`;
});
call.on("data", () => {});
call.on("close", () => {
  console.log(`[inject] done, grpc-status ${status || "(none)"}`);
  client.close();
  process.exit(status.startsWith("0") ? 0 : 1);
});

// Ending the call properly hands the microphone back to the emulator.
process.on("SIGTERM", () => call.end());
console.log(
  "[inject] feeding silence; the clip plays whenever the trigger file appears",
);
// Runs until it is killed. The trigger file is removed once the clip has played.
for (;;) {
  if (existsSync(triggerFile)) {
    // A trigger file that holds a path plays that clip (the voice enrolment
    // proof plays many); an empty one plays the clip of the command line.
    const named = readFileSync(triggerFile, "utf8").trim();
    const clip = named ? readWav(named) : { rate, pcm };
    const clipChunkBytes = (clip.rate * 2 * chunkMs) / 1000;
    console.log(`[inject] playing ${named || wavPath}`);
    for (let at = 0; at < clip.pcm.length; at += clipChunkBytes) {
      const chunk = clip.pcm.subarray(at, at + clipChunkBytes);
      call.write(packet(clip.rate, chunk));
      await sleep(chunkMs);
    }
    unlinkSync(triggerFile);
  }
  call.write(packet(rate, silence));
  await sleep(chunkMs);
}
