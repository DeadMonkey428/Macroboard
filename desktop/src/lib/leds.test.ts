import { describe, expect, it } from "vitest";
import { boardTime, frame, migrateLeds, type Leds } from "./leds";
import vectors from "./led_vectors.json";

describe("frame", () => {
  it("matches firmware/leds.py for every vector", () => {
    for (const v of vectors) {
      const out = frame(v.leds as Leds, v.t, v.pressed, v.since, (v.status ?? undefined) as Parameters<typeof frame>[4]);
      // sin/cos dürfen sich zwischen Python und JS im letzten Bit unterscheiden; +,-,*,/,sqrt sind exakt gleich.
      // Plasma: ±1 im Farbton → bis zu ±3 pro Kanal.
      const tol = ({ breathe: 1, twinkle: 1, plasma: 3 } as Record<string, number>)[v.leds.effect as string] ?? 0;
      const ctx = JSON.stringify({ effect: v.leds.effect, speed: v.leds.speed, t: v.t });
      expect(out.length, ctx).toBe(9);
      out.forEach((p, i) =>
        p.forEach((c, j) => {
          expect(Number.isInteger(c), ctx).toBe(true);
          expect(Math.abs(c - v.out[i][j]), `${ctx} px ${i}`).toBeLessThanOrEqual(tol);
        }),
      );
    }
  });
});

describe("migrateLeds (Config von Firmware ≤ 0.8)", () => {
  const old = (effect: string, press_color: Leds["press_color"]): Leds =>
    ({ effect, brightness: 77, speed: 5, colors: Array(9).fill([1, 2, 3]), press_color });
  const pick = (l: Leds) => [l.effect, l.press_effect, l.press_color, l.press_dur];
  it("liest alte Druckfarbe und reaktive Effekte wie die Firmware", () => {
    expect(pick(migrateLeds(old("rainbow", [1, 2, 3])))).toEqual(["rainbow", "glow", [1, 2, 3], 4]);
    expect(pick(migrateLeds(old("rainbow", null)))).toEqual(["rainbow", "off", [255, 255, 255], 4]);
    expect(pick(migrateLeds(old("reactive", null)))).toEqual(["dim", "fade", [255, 255, 255], 4]);
    expect(pick(migrateLeds(old("ripple", null)))).toEqual(["dim", "ring", null, 4]);
    const echoed = { ...old("reactive", [1, 2, 3]), press_effect: "glow" as const, press_dur: 7 };
    expect(pick(migrateLeds(echoed))).toEqual(["dim", "fade", [1, 2, 3], 7]);
  });
  it("lässt neue Configs unverändert", () => {
    const l = { ...old("static", null), press_effect: "ring" as const, press_dur: 7 };
    expect(migrateLeds(l)).toBe(l);
  });
});

describe("boardTime", () => {
  it("wraps the effect clock", () => {
    expect(boardTime(3000, [191000, 1000])).toBe(1.0);
  });
});
