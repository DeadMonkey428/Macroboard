import { describe, expect, it } from "vitest";
import { keyAt } from "./hit";

const rects = [
  { left: 0, top: 0, right: 10, bottom: 10 },
  { left: 20, top: 0, right: 30, bottom: 10 },
];

describe("keyAt", () => {
  it("findet die Taste unter dem Punkt", () => {
    expect(keyAt(rects, 5, 5)).toBe(0);
    expect(keyAt(rects, 25, 5)).toBe(1);
  });
  it("liefert null außerhalb", () => {
    expect(keyAt(rects, 15, 5)).toBeNull();
    expect(keyAt(rects, 5, 11)).toBeNull();
    expect(keyAt([], 0, 0)).toBeNull();
  });
  it("zählt Ränder mit", () => {
    expect(keyAt(rects, 10, 10)).toBe(0);
    expect(keyAt(rects, 20, 0)).toBe(1);
  });
});
