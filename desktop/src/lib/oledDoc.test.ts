import { describe, expect, it } from "vitest";
import { PIXELS, applyPaint, autoDoc, bitsToPages, decodePaint, encodePaint, hitElement, normalizeDoc, pagesToBits, invertBits } from "./oledDoc";

describe("normalizeDoc", () => {
  it("füllt fehlende Felder mit Standardwerten und begrenzt Werte", () => {
    const d = normalizeDoc(null);
    expect(d).toEqual({ icon: null, iconX: 0, iconY: 0, iconSize: 40, text: "", textSize: 8, font: "pixel", align: "left", textX: null, textY: null, invert: false, paint: "" });
    const e = normalizeDoc({ iconSize: 999, textSize: 99, align: "quer" as never, text: "Hi", font: "comic" as never });
    expect([e.iconSize, e.textSize, e.align, e.text, e.font]).toEqual([40, 24, "left", "Hi", "pixel"]);
    expect(normalizeDoc({ font: "mono" }).font).toBe("mono");
  });
});

describe("Positionen außerhalb des Bildes", () => {
  it("bleiben beim Laden erhalten (sonst zeigt die Vorschau etwas anderes als das Board)", () => {
    const d = normalizeDoc({ textX: -100, textY: -30, iconX: -60, iconY: 30 });
    expect([d.textX, d.textY, d.iconX, d.iconY]).toEqual([-100, -30, -60, 30]);
  });
});

describe("freie Textposition und Treffer", () => {
  it("textX/textY sind optional (null = automatisch) und werden begrenzt", () => {
    expect(normalizeDoc(null).textX).toBeNull();
    expect(normalizeDoc({ textX: 500, textY: -999 })).toMatchObject({ textX: 72, textY: -100 });
  });

  it("findet Text vor Icon (Text liegt oben), sonst Icon, sonst nichts", () => {
    const doc = normalizeDoc({ icon: { kind: "emoji", char: "🎧" }, iconX: 0, iconY: 0, iconSize: 40, text: "Hi" });
    const text = { x: 30, y: 10, w: 30, h: 12 };
    expect(hitElement(doc, text, 35, 15)).toBe("text"); // überlappt Icon, Text gewinnt
    expect(hitElement(doc, text, 5, 5)).toBe("icon");
    expect(hitElement(doc, text, 70, 38)).toBeNull();
    expect(hitElement(normalizeDoc({}), null, 5, 5)).toBeNull(); // kein Icon, kein Text
  });
});

describe("autoDoc", () => {
  it("baut das automatische Bild: Programm-Icon / Emoji links + Pixeltext, ohne Belegung die Tastennummer mittig", () => {
    expect(autoDoc(6, "host", "🚀", "Discord", true)).toMatchObject({ icon: { kind: "app" }, text: "Discord", font: "pixel", align: "left" });
    expect(autoDoc(2, "consumer", "🔊", "Lauter", false)).toMatchObject({ icon: { kind: "emoji", char: "🔊" }, text: "Lauter" });
    expect(autoDoc(4, "none", "", "—", false)).toMatchObject({ icon: null, text: "5", align: "center", textSize: 24 });
  });

  it("Programm-Taste ohne Programm-Icon (URL, spotify:, leer) zeigt das Emoji statt einer Lücke", () => {
    expect(autoDoc(0, "host", "🚀", "Programm wählen", false).icon).toEqual({ kind: "emoji", char: "🚀" });
  });

  it("bricht Text um, damit er in die Pixelschrift passt (neben Icon 7, sonst 12 Zeichen, höchstens 3 Zeilen)", () => {
    const withIcon = autoDoc(0, "host", "🚀", "Programm wählen", false).text.split("\n");
    expect(withIcon.length).toBeLessThanOrEqual(3);
    for (const l of withIcon) expect(l.length).toBeLessThanOrEqual(7);
    expect(withIcon.join(" ")).toContain("wählen");
    const noIcon = autoDoc(0, "combo", "", "Strg Shift Escape Taste", false).text.split("\n");
    for (const l of noIcon) expect(l.length).toBeLessThanOrEqual(12);
    expect(noIcon.join("")).not.toContain("…"); // gibt es in der Pixelschrift nicht
  });
});

describe("paint", () => {
  it("kodiert und dekodiert verlustfrei, leer bleibt leer", () => {
    const p = new Uint8Array(PIXELS);
    expect(encodePaint(p)).toBe("");
    p[0] = 1;
    p[2879] = 2;
    const round = decodePaint(encodePaint(p));
    expect(round[0]).toBe(1);
    expect(round[2879]).toBe(2);
    expect(decodePaint("").length).toBe(PIXELS);
    expect(decodePaint("kaputt!!").length).toBe(PIXELS); // nie Absturz
  });

  it("setzt Pixel an (1), aus (2) und lässt den Rest (0)", () => {
    const bits = new Uint8Array(PIXELS);
    bits[5] = 1;
    bits[6] = 1;
    const paint = new Uint8Array(PIXELS);
    paint[4] = 1; // an
    paint[5] = 2; // aus
    const out = applyPaint(bits, paint);
    expect([out[4], out[5], out[6], out[7]]).toEqual([1, 0, 1, 0]);
    expect(bits[5]).toBe(1); // Eingabe unverändert
  });
});

describe("Bits ↔ Display-Format", () => {
  it("Pixel (x=3, y=10) landet in Seite 1, Spalte 3, Bit 2", () => {
    const bits = new Uint8Array(PIXELS);
    bits[10 * 72 + 3] = 1;
    const pages = bitsToPages(bits);
    expect(pages.length).toBe(360);
    expect(pages[1 * 72 + 3]).toBe(1 << 2);
    expect(Array.from(pagesToBits(pages))).toEqual(Array.from(bits));
  });

  it("invertiert alle Pixel", () => {
    const bits = new Uint8Array(PIXELS);
    bits[0] = 1;
    const inv = invertBits(bits);
    expect(inv[0]).toBe(0);
    expect(inv[1]).toBe(1);
  });
});
