// OLED-Editor: Dokument → Pixel. Canvas-Teil (nicht in Vitest testbar) – die Pixel-Logik steckt in oledDoc.ts.
import { H, W, ditherToPages } from "./oled";
import { applyPaint, bitsToPages, decodePaint, invertBits, pagesToBits, type DocIcon, type OledDoc } from "./oledDoc";
import { loadImage } from "./icons";
import { lucideSvg, svgDataUrl } from "./lucide";

/** Icon des Dokuments als zeichenbare Quelle. appIconUrl = Programm-Icon der Taste (für kind "app"). */
async function iconSource(icon: DocIcon, size: number, appIconUrl: string | null): Promise<CanvasImageSource | string | null> {
  if (!icon) return null;
  if (icon.kind === "emoji") return icon.char;
  const url =
    icon.kind === "lucide" ? (lucideSvg(icon.name, size) ? svgDataUrl(lucideSvg(icon.name, size)!) : null)
    : icon.kind === "image" ? icon.dataUrl
    : appIconUrl;
  return url ? loadImage(url).catch(() => null) : null;
}

/** Icon + Text zeichnen → Dithering → Pixel (0/1 je Pixel, zeilenweise), noch ohne paint/invert. */
export async function renderBase(doc: OledDoc, appIconUrl: string | null): Promise<Uint8Array> {
  const canvas = document.createElement("canvas");
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  ctx.fillStyle = "#000";
  ctx.fillRect(0, 0, W, H);
  ctx.fillStyle = "#fff";

  const src = await iconSource(doc.icon, doc.iconSize, appIconUrl);
  if (typeof src === "string") {
    ctx.font = `${doc.iconSize * 0.8}px "Segoe UI Emoji", sans-serif`;
    ctx.textBaseline = "top";
    ctx.textAlign = "left";
    ctx.fillText(src, doc.iconX, doc.iconY + doc.iconSize * 0.1);
  } else if (src) {
    ctx.drawImage(src, doc.iconX, doc.iconY, doc.iconSize, doc.iconSize);
  }

  const lines = doc.text.split("\n").slice(0, 2).filter((l, i) => l || i === 0);
  if (doc.text.trim()) {
    ctx.font = `bold ${doc.textSize}px "Segoe UI", sans-serif`;
    ctx.textBaseline = "middle";
    ctx.textAlign = doc.align;
    const left = doc.icon && doc.align === "left" ? Math.max(0, doc.iconX + doc.iconSize + 2) : 1;
    const x = doc.align === "center" ? W / 2 : doc.align === "right" ? W - 1 : left;
    const lh = doc.textSize + 2;
    const top = H / 2 - ((lines.length - 1) * lh) / 2;
    lines.forEach((l, i) => ctx.fillText(l, x, top + i * lh, W - (doc.align === "left" ? left : 0)));
  }

  const rgba = ctx.getImageData(0, 0, W, H).data;
  const gray = new Uint8ClampedArray(W * H);
  for (let i = 0; i < gray.length; i++) gray[i] = 0.299 * rgba[i * 4] + 0.587 * rgba[i * 4 + 1] + 0.114 * rgba[i * 4 + 2];
  return pagesToBits(ditherToPages(gray));
}

/** Fertiges Bild: Basis + Pixel-Änderungen + Invertieren → Pixel und Seitenformat. */
export function finish(base: Uint8Array, doc: OledDoc): { bits: Uint8Array; pages: Uint8Array } {
  let bits = applyPaint(base, decodePaint(doc.paint));
  if (doc.invert) bits = invertBits(bits);
  return { bits, pages: bitsToPages(bits) };
}
