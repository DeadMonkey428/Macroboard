// @ts-ignore – Node-Typen sind im Projekt nicht installiert; Vitest läuft in Node, das Modul ist da
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { drawPixelText, pixelTextSize } from "./pixelfont";
import { W } from "./oled";

const FONT = new Uint8Array(readFileSync(new URL("./font5x8.bin", import.meta.url)));

/** Pixel als Text (# = an) im Ausschnitt – zum Vergleichen mit der bekannten Glyphe. */
function crop(bits: Uint8Array, x0: number, y0: number, w: number, h: number): string[] {
  return Array.from({ length: h }, (_, y) =>
    Array.from({ length: w }, (_, x) => (bits[(y0 + y) * W + x0 + x] ? "#" : ".")).join(""),
  );
}

describe("Pixelschrift 5×8", () => {
  it("zeichnet ein A genau wie die Firmware-Schrift", () => {
    const bits = new Uint8Array(W * 40);
    drawPixelText(bits, FONT, "A", 2, 3, 1);
    expect(crop(bits, 2, 3, 5, 7)).toEqual(["..#..", ".#.#.", "#...#", "#...#", "#####", "#...#", "#...#"]);
  });

  it("vergrößert ganzzahlig (2× = jedes Pixel 2×2)", () => {
    const bits = new Uint8Array(W * 40);
    drawPixelText(bits, FONT, "A", 0, 0, 2);
    expect(crop(bits, 0, 0, 10, 2)).toEqual(["....##....", "....##...."]);
  });

  it("kennt Umlaute und ß (Codepage 437)", () => {
    const a = new Uint8Array(W * 40);
    const b = new Uint8Array(W * 40);
    drawPixelText(a, FONT, "ä", 0, 0, 1);
    drawPixelText(b, FONT, "a", 0, 0, 1);
    expect(a.some((v) => v)).toBe(true);
    expect(Array.from(a)).not.toEqual(Array.from(b)); // nicht als Ersatzzeichen „a“
    const s = new Uint8Array(W * 40);
    drawPixelText(s, FONT, "ß", 0, 0, 1);
    expect(s.some((v) => v)).toBe(true);
  });

  it("zeigt unbekannte Zeichen als ?, nicht als zufällige Codepage-Glyphe", () => {
    const q = new Uint8Array(W * 40);
    drawPixelText(q, FONT, "?", 0, 0, 1);
    for (const ch of ["ñ", "É", "…"]) {
      const b = new Uint8Array(W * 40);
      drawPixelText(b, FONT, ch, 0, 0, 1);
      expect(Array.from(b), ch).toEqual(Array.from(q));
    }
  });

  it("misst Breite/Höhe (6 px je Zeichen inkl. Abstand, letzter Abstand entfällt)", () => {
    expect(pixelTextSize("Hi", 1)).toEqual({ w: 11, h: 8 });
    expect(pixelTextSize("Hi", 2)).toEqual({ w: 22, h: 16 });
    expect(pixelTextSize("", 1)).toEqual({ w: 0, h: 8 });
  });

  it("schneidet am Rand ab statt außerhalb zu schreiben", () => {
    const bits = new Uint8Array(W * 40);
    drawPixelText(bits, FONT, "WWWWWWWWWWWWWWWW", 60, 36, 1); // ragt rechts und unten hinaus
    expect(bits.length).toBe(W * 40);
    expect(bits[39 * W + 71]).toBeDefined();
  });
});
