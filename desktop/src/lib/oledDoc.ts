// OLED-Editor: Dokument-Modell und reine Pixel-Funktionen (getestet).
// Bild = Icon + Text rendern → Dithering → Pixel-Änderungen (paint) → ggf. invertieren → Seitenformat.
import { H, W, toBase64, wrapText } from "./oled";

export const PIXELS = W * H; // 2880

export type DocIcon =
  | { kind: "lucide"; name: string }
  | { kind: "app" }
  | { kind: "emoji"; char: string }
  | { kind: "image"; dataUrl: string }
  | null;

export interface OledDoc {
  icon: DocIcon;
  iconX: number;
  iconY: number;
  iconSize: number; // 8–40 px
  text: string;
  textSize: number; // 8–24 px (Pixelschrift: 8 = 1×, 16 = 2×, 24 = 3×)
  font: "pixel" | "sans" | "mono" | "bold";
  align: "left" | "center" | "right";
  /** freie Textposition (oben links); null = automatisch nach `align` */
  textX: number | null;
  textY: number | null;
  invert: boolean;
  /** Base64 von 2880 Bytes: 0 = unverändert, 1 = Pixel an, 2 = Pixel aus; "" = keine Änderungen */
  paint: string;
}

const clamp = (v: unknown, lo: number, hi: number, dflt: number) =>
  typeof v === "number" && Number.isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v))) : dflt;

export function normalizeDoc(d: Partial<OledDoc> | null | undefined): OledDoc {
  const x = d ?? {};
  return {
    icon: x.icon ?? null,
    // großzügig: gespeicherte Positionen dürfen sich beim Laden nicht ändern (Vorschau = Board)
    iconX: clamp(x.iconX, -200, W, 0),
    iconY: clamp(x.iconY, -100, H, 0),
    iconSize: clamp(x.iconSize, 8, 40, 40),
    text: typeof x.text === "string" ? x.text : "",
    textSize: clamp(x.textSize, 8, 24, 8),
    font: x.font === "sans" || x.font === "mono" || x.font === "bold" ? x.font : "pixel",
    align: x.align === "center" || x.align === "right" ? x.align : "left",
    textX: x.textX == null ? null : clamp(x.textX, -200, W, 0),
    textY: x.textY == null ? null : clamp(x.textY, -100, H, 0),
    invert: x.invert === true,
    paint: typeof x.paint === "string" ? x.paint : "",
  };
}

/** Automatisches Bild einer Taste (ohne eigenes Design): Icon links + Pixeltext; ohne Belegung groß die Nummer.
 *  appIcon = für die Programm-Taste gibt es ein Programm-Icon (sonst Emoji, z. B. bei URLs). */
export function autoDoc(key: number, entryType: string, faceIcon: string, faceText: string, appIcon: boolean): OledDoc {
  if (entryType === "none") return normalizeDoc({ text: String(key + 1), textSize: 24, align: "center" });
  const icon: DocIcon =
    entryType === "host" && appIcon ? { kind: "app" } : faceIcon ? { kind: "emoji", char: faceIcon } : null;
  // Pixelschrift 6 px je Zeichen: neben dem 24-px-Icon passen 7, sonst 12; „…“ gibt es in der Schrift nicht
  const text = wrapText(faceText, icon ? 7 : 12, 3).join("\n").replace(/…/g, ".");
  return normalizeDoc({ icon, iconSize: 24, iconY: 8, text, align: icon ? "left" : "center" });
}

export function encodePaint(paint: Uint8Array): string {
  return paint.some((v) => v !== 0) ? toBase64(paint) : "";
}

export function decodePaint(b64: string): Uint8Array {
  const out = new Uint8Array(PIXELS);
  if (!b64) return out;
  try {
    const raw = atob(b64);
    for (let i = 0; i < Math.min(raw.length, PIXELS); i++) out[i] = raw.charCodeAt(i) <= 2 ? raw.charCodeAt(i) : 0;
  } catch {
    /* kaputte Daten → keine Änderungen */
  }
  return out;
}

/** bits: 1 Byte je Pixel (0/1), zeilenweise. */
export function applyPaint(bits: Uint8Array, paint: Uint8Array): Uint8Array {
  return bits.map((b, i) => (paint[i] === 1 ? 1 : paint[i] === 2 ? 0 : b));
}

export function invertBits(bits: Uint8Array): Uint8Array {
  return bits.map((b) => (b ? 0 : 1));
}

/** Pixel (zeilenweise) → SSD1306-Seitenformat (Byte page*72+x, Bit y%8). */
export function bitsToPages(bits: Uint8Array): Uint8Array {
  const out = new Uint8Array(W * (H / 8));
  for (let y = 0; y < H; y++)
    for (let x = 0; x < W; x++) if (bits[y * W + x]) out[(y >> 3) * W + x] |= 1 << (y & 7);
  return out;
}

export function pagesToBits(pages: Uint8Array): Uint8Array {
  const out = new Uint8Array(PIXELS);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) out[y * W + x] = (pages[(y >> 3) * W + x] >> (y & 7)) & 1;
  return out;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

const inside = (r: Rect, x: number, y: number) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;

/** Welches Element liegt unter dem Punkt (in OLED-Pixeln)? Text liegt über dem Icon. */
export function hitElement(doc: OledDoc, textRect: Rect | null, x: number, y: number): "text" | "icon" | null {
  if (textRect && doc.text.trim() && inside(textRect, x, y)) return "text";
  if (doc.icon && inside({ x: doc.iconX, y: doc.iconY, w: doc.iconSize, h: doc.iconSize }, x, y)) return "icon";
  return null;
}
