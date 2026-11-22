import { describe, expect, it } from "vitest";
import { CODE_TO_HID, comboLabel, fits } from "./keys";

describe("CODE_TO_HID", () => {
  it("maps known codes", () => {
    expect(CODE_TO_HID.KeyA).toBe(4);
    expect(CODE_TO_HID.Digit1).toBe(30);
    expect(CODE_TO_HID.Enter).toBe(40);
    expect(CODE_TO_HID.Escape).toBe(41);
    expect(CODE_TO_HID.F13).toBe(104);
    expect(CODE_TO_HID.ControlLeft).toBe(224);
    expect(CODE_TO_HID.MetaLeft).toBe(227);
    expect(CODE_TO_HID.AltRight).toBe(230);
  });

  it("is unique and covers 0x04-0x73 except 0x32 plus 224-231", () => {
    const hids = Object.values(CODE_TO_HID);
    expect(new Set(hids).size).toBe(hids.length);
    const want: number[] = [];
    for (let h = 0x04; h <= 0x73; h++) if (h !== 0x32) want.push(h);
    for (let h = 224; h <= 231; h++) want.push(h);
    expect([...hids].sort((a, b) => a - b)).toEqual(want);
  });
});

describe("comboLabel", () => {
  it("puts modifiers first", () => {
    expect(comboLabel([224, 225, 41]).startsWith("Strg+Shift+")).toBe(true);
    expect(comboLabel([41, 231, 228, 224, 230])).toBe("Strg+AltGr+Win+Esc");
  });

  it("uses the layout map", () => {
    expect(comboLabel([4], new Map([["KeyA", "a"]]))).toBe("A");
    // „ß“ würde mit toUpperCase() zu „SS“ – dann lieber Originalzeichen
    expect(comboLabel([45], new Map([["Minus", "ß"]]))).toBe("ß");
  });
});

describe("fits", () => {
  it("rejects the 7th non-modifier, the 9th code and duplicates", () => {
    expect(fits([4, 5, 6, 7, 8], 9)).toBe(true);
    expect(fits([4, 5, 6, 7, 8, 9], 10)).toBe(false);
    expect(fits([224, 225, 226, 227, 228, 229, 230, 231], 4)).toBe(false);
    expect(fits([224, 225, 226, 227, 228, 229, 230], 4)).toBe(true);
    expect(fits([224, 4], 4)).toBe(false);
  });
});
