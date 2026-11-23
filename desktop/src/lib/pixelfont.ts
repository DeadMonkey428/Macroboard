// Pixelschrift 5×8 – dieselbe wie in der Firmware (font5x8.bin: 2 Bytes Kopf, 256 Zeichen × 5 Spalten,
// Bit 0 = oberste Zeile). Gestochen scharf auch in klein, ganzzahlig vergrößerbar (1×, 2×, 3×).
import { H, W } from "./oled";

/** Unicode → Codepage-437-Position der Schrift (Umlaute, ß, °, …). */
const CP437: Record<string, number> = {
  Ä: 0x8e, Ö: 0x99, Ü: 0x9a, ä: 0x84, ö: 0x94, ü: 0x81, ß: 0xe1, é: 0x82, è: 0x8a, à: 0x85, "°": 0xf8, "€": 0xee, "µ": 0xe6,
};

const code = (ch: string) => CP437[ch] ?? (ch.charCodeAt(0) < 0x80 ? ch.charCodeAt(0) : 0x3f /* ? */);

export function pixelTextSize(text: string, scale: number): { w: number; h: number } {
  const n = [...text].length;
  return { w: n ? (n * 6 - 1) * scale : 0, h: 8 * scale };
}

/** Text in `bits` (72×40, 1 Byte je Pixel) setzen, oben links bei (x, y). */
export function drawPixelText(bits: Uint8Array, font: Uint8Array, text: string, x: number, y: number, scale: number) {
  let cx = Math.round(x);
  const y0 = Math.round(y);
  for (const ch of text) {
    const g = 2 + code(ch) * 5;
    for (let col = 0; col < 5; col++) {
      const column = font[g + col] ?? 0;
      for (let row = 0; row < 8; row++) {
        if (!((column >> row) & 1)) continue;
        for (let sy = 0; sy < scale; sy++)
          for (let sx = 0; sx < scale; sx++) {
            const px = cx + col * scale + sx;
            const py = y0 + row * scale + sy;
            if (px >= 0 && px < W && py >= 0 && py < H) bits[py * W + px] = 1;
          }
      }
    }
    cx += 6 * scale;
  }
}

let loaded: Promise<Uint8Array> | null = null;
/** Schriftdatei einmal laden (in der App per Vite-URL). */
export function loadPixelFont(): Promise<Uint8Array> {
  return (loaded ??= import("./font5x8.bin?url").then((m) => fetch(m.default)).then((r) => r.arrayBuffer()).then((b) => new Uint8Array(b)));
}
