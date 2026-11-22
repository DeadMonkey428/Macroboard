import { describe, expect, it } from "vitest";
import { Recorder } from "./recorder";

function rec() {
  const done: number[][] = [];
  const r = new Recorder((codes) => done.push(codes));
  return { r, done };
}

describe("Recorder", () => {
  it("nimmt eine Kombination auf und ist fertig, wenn alles losgelassen ist", () => {
    const { r, done } = rec();
    r.start();
    r.key("keydown", "ControlLeft", false);
    r.key("keydown", "ShiftLeft", false);
    r.key("keydown", "Escape", false);
    r.key("keydown", "Escape", true); // Autorepeat
    expect(r.codes).toEqual([224, 225, 41]);
    r.key("keyup", "Escape", false);
    r.key("keyup", "ShiftLeft", false);
    expect(r.active).toBe(true);
    r.key("keyup", "ControlLeft", false);
    expect(r.active).toBe(false);
    expect(done).toEqual([[224, 225, 41]]);
  });

  it("abbrechen speichert nichts – auch wenn Windows das Loslassen von Win verschluckt", () => {
    const { r, done } = rec();
    r.start();
    r.key("keydown", "ShiftLeft", false);
    r.key("keydown", "MetaLeft", false);
    r.key("keyup", "ShiftLeft", false); // keyup von MetaLeft kommt nie
    expect(r.active).toBe(true);
    r.cancel();
    expect(r.active).toBe(false);
    expect(done).toEqual([]);
  });

  it("stop übernimmt das bisher Aufgenommene", () => {
    const { r, done } = rec();
    r.start();
    r.key("keydown", "ShiftLeft", false);
    r.key("keydown", "MetaLeft", false);
    r.stop();
    expect(done).toEqual([[225, 227]]);
    expect(r.active).toBe(false);
  });

  it("ignoriert Tasten, wenn nicht aktiv, und Loslassen von vorher gedrückten Tasten", () => {
    const { r, done } = rec();
    expect(r.key("keydown", "KeyA", false)).toBe(false); // nicht geschluckt
    r.start();
    expect(r.key("keyup", "Enter", false)).toBe(true); // Enter vom Klick davor – geschluckt, beendet nichts
    expect(r.active).toBe(true);
    r.stop();
    expect(done).toEqual([]); // nichts aufgenommen → nichts übernehmen
  });
});
