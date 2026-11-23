import { describe, expect, it } from "vitest";
import { entryAt, parseSlot, slotId, slotLabel, withEntry, type Keymap } from "./keymap";

const none = { type: "none" } as const;
const map = (): Keymap => ({
  keys: [{ type: "host", hold: { type: "combo", codes: [4] } }, none, none, none, none, none, none, none, none],
  layer: [none, { type: "consumer", code: 233 }, none, none, none, none, none, none, none],
});

describe("Slots", () => {
  it("baut und liest Slot-IDs wie das Board", () => {
    expect(slotId(3, 0, "tap")).toBe("3");
    expect(slotId(3, 1, "hold")).toBe("L3.hold");
    expect(parseSlot("L8.double")).toEqual({ key: 8, layer: 1, gesture: "double" });
    expect(parseSlot("3")).toEqual({ key: 3, layer: 0, gesture: "tap" });
    for (const bad of ["9", "x", "3.long", ""]) expect(parseSlot(bad)).toBeNull();
  });

  it("benennt Slots kurz", () => {
    expect(slotLabel("3")).toBe("T4");
    expect(slotLabel("L0.hold")).toBe("T1 E2 lang");
    expect(slotLabel("2.double")).toBe("T3 2×");
  });
});

describe("Einträge je Ansicht", () => {
  it("liest den schlichten Eintrag einer Geste", () => {
    expect(entryAt(map(), 0, 0, "tap")).toEqual({ type: "host" });
    expect(entryAt(map(), 0, 0, "hold")).toEqual({ type: "combo", codes: [4] });
    expect(entryAt(map(), 0, 0, "double")).toEqual(none);
    expect(entryAt(map(), 1, 1, "tap")).toEqual({ type: "consumer", code: 233 });
    expect(entryAt({ keys: map().keys }, 1, 1, "tap")).toEqual(none); // alte Config ohne layer
  });

  it("schreibt Tippen, ohne die Gesten zu verlieren", () => {
    const m = withEntry(map(), 0, 0, "tap", { type: "combo", codes: [5] });
    expect(m.keys[0]).toEqual({ type: "combo", codes: [5], hold: { type: "combo", codes: [4] } });
  });

  it("schreibt und löscht Gesten; leere Gesten verschwinden", () => {
    let m = withEntry(map(), 0, 0, "double", { type: "host" });
    expect(m.keys[0].double).toEqual({ type: "host" });
    m = withEntry(m, 0, 0, "hold", none);
    expect(m.keys[0]).toEqual({ type: "host", double: { type: "host" } });
  });

  it("Ebenen-Taste hat keine Gesten (wie die Firmware)", () => {
    const m = withEntry(map(), 0, 0, "tap", { type: "layer" });
    expect(m.keys[0]).toEqual({ type: "layer" });
    expect(withEntry(m, 0, 0, "hold", { type: "host" }).keys[0]).toEqual({ type: "layer" });
  });

  it("legt eine fehlende Ebene 2 an und ändert das Original nicht", () => {
    const orig = { keys: map().keys };
    const m = withEntry(orig, 4, 1, "tap", { type: "host" });
    expect(m.layer?.length).toBe(9);
    expect(m.layer?.[4]).toEqual({ type: "host" });
    expect(orig).not.toHaveProperty("layer");
    expect(map().keys[0]).toEqual(withEntry(map(), 1, 0, "tap", none).keys[0]);
  });
});
