import { describe, expect, it } from "vitest";
import { boardTime, frame, type Leds } from "./leds";
import vectors from "./led_vectors.json";

describe("frame", () => {
  it("matches firmware/leds.py for every vector", () => {
    for (const v of vectors) {
      const out = frame(v.leds as Leds, v.t, v.pressed);
      const tol = v.leds.effect === "breathe" ? 1 : 0;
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

describe("boardTime", () => {
  it("wraps the effect clock", () => {
    expect(boardTime(3000, [191000, 1000])).toBe(1.0);
  });
});
