import { describe, expect, it } from "vitest";
import { filterSounds, keysFor } from "./soundboard";
import type { Action, Sound } from "./store";

const s = (id: string, name: string): Sound => ({ id, name, file: `${id}.mp3`, volume: 1 });
const lib = [s("s100", "Tada"), s("s300", "TÜR-Knall"), s("s200", "applaus"), s("s300_1", "Zug")];

describe("Soundboard: suchen und sortieren", () => {
  it("sucht ohne Groß/Klein, auch mit Umlauten, Leerzeichen egal", () => {
    expect(filterSounds(lib, "  tür ", "name").map((x) => x.name)).toEqual(["TÜR-Knall"]);
    expect(filterSounds(lib, "A", "name").map((x) => x.name)).toEqual(["applaus", "Tada", "TÜR-Knall"]);
    expect(filterSounds(lib, "xyz", "name")).toEqual([]);
  });

  it("sortiert nach Name (deutsch) oder Neueste zuerst", () => {
    expect(filterSounds(lib, "", "name").map((x) => x.name)).toEqual(["applaus", "Tada", "TÜR-Knall", "Zug"]);
    expect(filterSounds(lib, "", "new").map((x) => x.id)).toEqual(["s300_1", "s300", "s200", "s100"]);
  });

  it("ändert die Bibliothek nicht", () => {
    filterSounds(lib, "", "name");
    expect(lib[0].id).toBe("s100");
  });

  it("findet die Tasten, die einen Sound spielen", () => {
    const a = (kind: "open" | "sound", target: string): Action => ({ kind, target, args: "", label: "" });
    const actions = { "6": a("sound", "s100"), "L0.hold": a("sound", "s100"), "1": a("sound", "s100"), "2": a("open", "s100"), "3": a("sound", "s200") };
    expect(keysFor(actions, "s100")).toEqual(["L0.hold", "1", "6"]);
    expect(keysFor(actions, "s999")).toEqual([]);
  });
});
