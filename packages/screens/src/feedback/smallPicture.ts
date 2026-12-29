/** The server takes 500,000 bytes a picture; this leaves room. */
const BYTES_MAX = 350_000;

/** The longest side and the JPEG quality to try, the best first. */
const TRIES = [
  { side: 1_600, quality: 0.85 },
  { side: 1_600, quality: 0.6 },
  { side: 1_000, quality: 0.6 },
  { side: 700, quality: 0.5 },
] as const;

async function drawn(file: Blob): Promise<HTMLImageElement> {
  const address = URL.createObjectURL(file);
  try {
    const picture = new Image();
    picture.src = address;
    await picture.decode();
    return picture;
  } finally {
    URL.revokeObjectURL(address);
  }
}

const jpegOf = (canvas: HTMLCanvasElement, quality: number) =>
  new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/jpeg", quality),
  );

const base64Of = (file: Blob) =>
  new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error);
    reader.onload = () => resolve(String(reader.result).replace(/^[^,]*,/, ""));
    reader.readAsDataURL(file);
  });

/**
 * A picture of any kind the browser can show, as the base64 of a small JPEG.
 * Undefined when it cannot be read.
 */
export async function smallPicture(file: Blob): Promise<string | undefined> {
  try {
    const picture = await drawn(file);
    const { naturalWidth: width, naturalHeight: height } = picture;
    for (const { side, quality } of TRIES) {
      const scale = Math.min(1, side / Math.max(width, height));
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, Math.round(width * scale));
      canvas.height = Math.max(1, Math.round(height * scale));
      const pen = canvas.getContext("2d");
      if (!pen) return undefined;
      // A JPEG has no see-through parts.
      pen.fillStyle = "white";
      pen.fillRect(0, 0, canvas.width, canvas.height);
      pen.drawImage(picture, 0, 0, canvas.width, canvas.height);
      const jpeg = await jpegOf(canvas, quality);
      if (jpeg && jpeg.size <= BYTES_MAX) return await base64Of(jpeg);
    }
  } catch {
    // Not a picture, or a kind this browser cannot show.
  }
  return undefined;
}
