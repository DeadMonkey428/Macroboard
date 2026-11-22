export const W = 72;
export const H = 40;

/** Graustufen (72×40, zeilenweise, 0=schwarz) → Floyd-Steinberg → SSD1306-Seitenformat (360 Bytes). */
export function ditherToPages(gray: Uint8ClampedArray): Uint8Array {
  const g = Float32Array.from(gray);
  const out = new Uint8Array(W * H / 8);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      const on = g[i] >= 128;
      const err = g[i] - (on ? 255 : 0);
      if (on) out[(y >> 3) * W + x] |= 1 << (y & 7);
      if (x + 1 < W) g[i + 1] += (err * 7) / 16;
      if (y + 1 < H) {
        if (x > 0) g[i + W - 1] += (err * 3) / 16;
        g[i + W] += (err * 5) / 16;
        if (x + 1 < W) g[i + W + 1] += err / 16;
      }
    }
  }
  return out;
}

/** Wortweiser Umbruch nach Zeichenzahl; zu lange Wörter werden geteilt, Überlauf endet mit „…“. */
export function wrapText(text: string, maxChars: number, maxLines: number): string[] {
  const lines: string[] = [];
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const last = lines.length - 1;
    if (last >= 0 && lines[last].length + 1 + word.length <= maxChars) lines[last] += " " + word;
    else for (let i = 0; i < word.length; i += maxChars) lines.push(word.slice(i, i + maxChars));
  }
  if (lines.length <= maxLines) return lines;
  const rest = lines.slice(maxLines - 1).join(" ");
  return [...lines.slice(0, maxLines - 1), rest.slice(0, maxChars - 1).trimEnd() + "…"];
}

export function toBase64(bytes: Uint8Array): string {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

const LINE = 12;

/** Zeichnet das Tastengesicht auf 72×40 (schwarz, Symbol weiß) und liefert das Displaybild. */
export async function renderFace(face: { icon?: CanvasImageSource | string; text: string }): Promise<Uint8Array> {
  const canvas = typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
  const ctx = canvas.getContext("2d") as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  ctx.fillStyle = "#000";
  ctx.fillRect(0, 0, W, H);
  ctx.fillStyle = "#fff";
  ctx.textBaseline = "middle";

  const icon = face.icon;
  const hasIcon = !!icon; // keyFace liefert "" für „kein Symbol“
  if (typeof icon === "string" && icon) {
    ctx.font = "30px sans-serif";
    ctx.textAlign = "center";
    ctx.fillText(icon, 20, H / 2, 40);
  } else if (icon && typeof icon !== "string") {
    const src = icon as { naturalWidth?: number; naturalHeight?: number; width?: unknown; height?: unknown };
    const iw = src.naturalWidth || (typeof src.width === "number" ? src.width : 40);
    const ih = src.naturalHeight || (typeof src.height === "number" ? src.height : 40);
    const k = 40 / Math.max(iw, ih);
    ctx.drawImage(icon, (40 - iw * k) / 2, (40 - ih * k) / 2, iw * k, ih * k);
  }

  ctx.font = "bold 11px sans-serif";
  const left = hasIcon ? 41 : 0;
  const width = W - left;
  // ponytail: Zeichenzahl über die Breite von „n“ geschätzt; fillText(maxWidth) staucht Ausreißer
  const maxChars = Math.max(1, Math.floor(width / ctx.measureText("n").width));
  const lines = wrapText(face.text, maxChars, hasIcon ? 2 : 3);
  ctx.textAlign = hasIcon ? "left" : "center";
  const x = hasIcon ? left : W / 2;
  const y0 = (H - lines.length * LINE) / 2 + LINE / 2;
  lines.forEach((l, i) => ctx.fillText(l, x, y0 + i * LINE, width));

  const rgba = ctx.getImageData(0, 0, W, H).data;
  const gray = new Uint8ClampedArray(W * H);
  for (let i = 0; i < gray.length; i++) gray[i] = 0.299 * rgba[i * 4] + 0.587 * rgba[i * 4 + 1] + 0.114 * rgba[i * 4 + 2];
  return ditherToPages(gray);
}
