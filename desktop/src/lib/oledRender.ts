// OLED-Editor: Dokument → Pixel. Canvas-Teil (nicht in Vitest testbar) – die Pixel-Logik steckt in oledDoc.ts.
import { H, W, ditherToPages } from "./oled";
import { applyPaint, bitsToPages, decodePaint, invertBits, pagesToBits, type DocIcon, type OledDoc, type Rect } from "./oledDoc";
import { loadImage } from "./icons";
import { lucideSvg, svgDataUrl } from "./lucide";
import { drawPixelText, loadPixelFont, pixelTextSize } from "./pixelfont";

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
  return (await renderLayout(doc, appIconUrl)).bits;
}

/** Wie renderBase, liefert zusätzlich den Rahmen des Textes (zum Anfassen/Verschieben im Editor). */
export async function renderLayout(doc: OledDoc, appIconUrl: string | null): Promise<{ bits: Uint8Array; textRect: Rect | null }> {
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

  // Icon: gerastert (Dithering bildet Graustufen nach)
  const rgba = ctx.getImageData(0, 0, W, H).data;
  const gray = new Uint8ClampedArray(W * H);
  for (let i = 0; i < gray.length; i++) gray[i] = 0.299 * rgba[i * 4] + 0.587 * rgba[i * 4 + 1] + 0.114 * rgba[i * 4 + 2];
  const bits = pagesToBits(ditherToPages(gray));

  // Text: immer scharf – Pixelschrift direkt gesetzt, andere Schriften mit harter Schwelle statt Raster
  const lines = doc.text.split("\n").slice(0, 3).filter((l, i) => l || i === 0);
  let textRect: Rect | null = null;
  if (doc.text.trim()) {
    const pixel = doc.font === "pixel";
    const scale = Math.min(3, Math.max(1, Math.round(doc.textSize / 8)));
    const tctx = pixel ? null : textCanvas(doc);
    const lh = pixel ? 9 * scale : doc.textSize + 2;
    const width = (l: string) => (pixel ? pixelTextSize(l, scale).w : Math.ceil(tctx!.measureText(l).width));
    const w = Math.max(...lines.map(width));
    const h = pixel ? lines.length * lh - scale : lines.length * lh;
    let x: number, y: number;
    if (doc.textX != null && doc.textY != null) {
      [x, y] = [doc.textX, doc.textY]; // frei verschoben
    } else {
      // automatisch: neben dem Icon bzw. nach Ausrichtung, senkrecht mittig
      const left = doc.icon && doc.align === "left" ? Math.max(0, doc.iconX + doc.iconSize + 2) : 1;
      x = doc.align === "center" ? Math.round((W - w) / 2) : doc.align === "right" ? W - 1 - w : left;
      y = Math.round((H - h) / 2);
    }
    if (pixel) {
      const font = await loadPixelFont();
      lines.forEach((l, i) => drawPixelText(bits, font, l, x, y + i * lh, scale));
    } else {
      lines.forEach((l, i) => tctx!.fillText(l, x, y + i * lh));
      const t = tctx!.getImageData(0, 0, W, H).data;
      for (let i = 0; i < W * H; i++) if (t[i * 4] >= 128) bits[i] = 1;
    }
    textRect = { x, y, w, h };
  }
  return { bits, textRect };
}

const TTF: Record<string, string> = {
  sans: `bold %spx "Segoe UI", sans-serif`,
  mono: `bold %spx Consolas, "Cascadia Mono", monospace`,
  bold: `%spx "Arial Black", "Segoe UI Black", sans-serif`,
};

/** Eigene Zeichenfläche für Text in einer Systemschrift (ohne Kantenglättung gegen Matsch bei kleiner Größe). */
function textCanvas(doc: OledDoc): CanvasRenderingContext2D {
  const c = document.createElement("canvas");
  c.width = W;
  c.height = H;
  const t = c.getContext("2d", { willReadFrequently: true })!;
  t.fillStyle = "#000";
  t.fillRect(0, 0, W, H);
  t.fillStyle = "#fff";
  t.font = (TTF[doc.font] ?? TTF.sans).replace("%s", String(doc.textSize));
  t.textBaseline = "top";
  t.textAlign = "left";
  return t;
}

/** Fertiges Bild: Basis + Pixel-Änderungen + Invertieren → Pixel und Seitenformat. */
export function finish(base: Uint8Array, doc: OledDoc): { bits: Uint8Array; pages: Uint8Array } {
  let bits = applyPaint(base, decodePaint(doc.paint));
  if (doc.invert) bits = invertBits(bits);
  return { bits, pages: bitsToPages(bits) };
}
