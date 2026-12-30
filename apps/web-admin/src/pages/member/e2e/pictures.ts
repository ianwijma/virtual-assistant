/// <reference types="node" />
import { crc32, deflateSync } from "node:zlib";

/** Pictures for the end-to-end specs, and what a page painted of them. */

/** A small PNG picture for an upload: one colour fading into another. */
export function picture(name: string, from: number[], to: number[]) {
  const width = 320;
  const height = 240;
  // Each line starts with its filter byte, 0.
  const pixels = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const part = (x / width + y / height) / 2;
      for (const [channel, start] of from.entries()) {
        pixels[y * (width * 3 + 1) + 1 + x * 3 + channel] = Math.round(
          start + ((to[channel] ?? 0) - start) * part,
        );
      }
    }
  }
  const chunk = (type: string, body: Buffer) => {
    const typed = Buffer.concat([Buffer.from(type), body]);
    const framed = Buffer.alloc(typed.length + 8);
    framed.writeUInt32BE(body.length, 0);
    typed.copy(framed, 4);
    framed.writeUInt32BE(crc32(typed), framed.length - 4);
    return framed;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8); // 8 bits, RGB
  return {
    name,
    mimeType: "image/png",
    buffer: Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk("IHDR", header),
      chunk("IDAT", deflateSync(pixels)),
      chunk("IEND", Buffer.alloc(0)),
    ]),
  };
}

/**
 * The colour of the top left corner of each element's background picture, to
 * tell them apart. It fails for a picture that does not load.
 */
export function cornerColours(elements: Element[]): Promise<string[]> {
  return Promise.all(
    elements.map(async (element) => {
      const address = getComputedStyle(element).backgroundImage.slice(5, -2);
      const image = new Image();
      image.src = address;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      const context = canvas.getContext("2d");
      context?.drawImage(image, 0, 0, 1, 1, 0, 0, 1, 1);
      return String(context?.getImageData(0, 0, 1, 1).data);
    }),
  );
}
