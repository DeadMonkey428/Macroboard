import { describe, expect, it } from "vitest";
import { ditherToPages, toBase64, wrapText } from "./oled";

const W = 72, H = 40;
const fill = (v: number) => new Uint8ClampedArray(W * H).fill(v);
const bitsSet = (b: Uint8Array) => b.reduce((n, x) => n + x.toString(2).split("1").length - 1, 0);

describe("ditherToPages", () => {
  it("liefert 360 Bytes, weiß = alle Bits an, schwarz = aus", () => {
    expect(ditherToPages(fill(0)).length).toBe(360);
    expect(ditherToPages(fill(255)).every((b) => b === 0xff)).toBe(true);
    expect(ditherToPages(fill(0)).every((b) => b === 0)).toBe(true);
  });

  it("legt ein einzelnes Pixel ins Seitenformat (x=3, y=10 → Byte 1*72+3, Bit 2)", () => {
    const g = fill(0);
    g[10 * W + 3] = 255;
    const p = ditherToPages(g);
    expect(p[1 * 72 + 3]).toBe(1 << 2);
    expect(bitsSet(p)).toBe(1);
  });

  it("rastert 50 % Grau zu etwa halb gesetzten Bits", () => {
    const ratio = bitsSet(ditherToPages(fill(128))) / (W * H);
    expect(ratio).toBeGreaterThan(0.4);
    expect(ratio).toBeLessThan(0.6);
    const r2 = bitsSet(ditherToPages(fill(127))) / (W * H);
    expect(r2).toBeGreaterThan(0.4);
    expect(r2).toBeLessThan(0.6);
  });
});

describe("wrapText", () => {
  it("bricht an Wörtern um", () => {
    expect(wrapText("Strg Shift Esc", 6, 3)).toEqual(["Strg", "Shift", "Esc"]);
    expect(wrapText("Play/Pause", 12, 2)).toEqual(["Play/Pause"]);
    expect(wrapText("a b c", 5, 2)).toEqual(["a b c"]);
  });

  it("kürzt mit … wenn zu lang", () => {
    expect(wrapText("Visual Studio Code Insiders", 8, 2)).toEqual(["Visual", "Studio…"]);
    expect(wrapText("Einstellungen", 6, 2)).toEqual(["Einste", "llung…"]);
  });

  it("gibt bei leerem Text keine Zeilen", () => {
    expect(wrapText("  ", 6, 2)).toEqual([]);
  });
});

describe("toBase64", () => {
  it("kodiert Bytes", () => {
    expect(toBase64(new Uint8Array([0, 1, 2, 253, 254, 255]))).toBe("AAEC/f7/");
    expect(toBase64(new TextEncoder().encode("Man"))).toBe("TWFu");
    expect(toBase64(new Uint8Array(360)).length).toBe(480);
  });
});
