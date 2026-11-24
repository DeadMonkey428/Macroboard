import { describe, expect, it } from "vitest";
import { UndoStack, actionDiff, clearKey, keyBundle, putBundle, relabelSound, swapKeys } from "./edits";
import type { Keymap } from "./keymap";
import type { Action } from "./store";

const act = (target: string): Action => ({ kind: "open", target, args: "", label: "" });
const N = { type: "none" } as const;
function sample(): { map: Keymap; actions: Record<string, Action> } {
  const keys = Array.from({ length: 9 }, () => ({ ...N })) as Keymap["keys"];
  keys[0] = { type: "host", hold: { type: "combo", codes: [4] } };
  keys[1] = { type: "consumer", code: 205, double: { type: "host" } };
  const layer = Array.from({ length: 9 }, () => ({ ...N })) as Keymap["keys"];
  layer[0] = { type: "host" };
  return { map: { keys, layer }, actions: { "0": act("a"), "1.double": act("b"), L0: act("c"), "0.hold": act("x") } };
}

describe("Tasten als Ganzes", () => {
  it("nimmt eine Taste mit allen Gesten und Aktionen und setzt sie woanders ein", () => {
    const { map, actions } = sample();
    const b = keyBundle(map, actions, 0, 0);
    expect(b.entry).toEqual({ type: "host", hold: { type: "combo", codes: [4] } });
    expect(b.actions).toEqual({ tap: act("a"), hold: act("x") });
    const r = putBundle(map, actions, 5, 0, b);
    expect(r.map.keys[5]).toEqual(map.keys[0]);
    expect(r.actions["5"]).toEqual(act("a"));
    expect(r.actions["5.hold"]).toEqual(act("x"));
    expect(r.map.keys[0]).toEqual(map.keys[0]); // Quelle bleibt
    expect(map.keys[5]).toEqual(N); // Eingabe unverändert
  });

  it("ersetzt beim Einsetzen alte Aktionen der Ziel-Taste", () => {
    const { map, actions } = sample();
    const r = putBundle(map, actions, 1, 0, keyBundle(map, actions, 5, 0));
    expect(r.map.keys[1]).toEqual(N);
    expect(r.actions["1.double"]).toBeUndefined();
  });

  it("tauscht zwei Tasten derselben Ebene, Ebene 2 bleibt", () => {
    const { map, actions } = sample();
    const r = swapKeys(map, actions, 0, 1, 0);
    expect(r.map.keys[0]).toEqual(map.keys[1]);
    expect(r.map.keys[1]).toEqual(map.keys[0]);
    expect(r.actions["0.double"]).toEqual(act("b"));
    expect(r.actions["1"]).toEqual(act("a"));
    expect(r.actions["1.hold"]).toEqual(act("x"));
    expect(r.actions["0"]).toBeUndefined();
    expect(r.actions.L0).toEqual(act("c"));
  });

  it("leert eine Taste auf Ebene 2", () => {
    const { map, actions } = sample();
    const r = clearKey(map, actions, 0, 1);
    expect(r.map.layer?.[0]).toEqual(N);
    expect(r.actions.L0).toBeUndefined();
    expect(r.actions["0"]).toEqual(act("a"));
  });
});

describe("actionDiff", () => {
  it("liefert nur geänderte Slots, gelöschte als null", () => {
    const a = { "0": act("a"), "1": act("b") };
    const b = { "0": act("a"), "2": act("c") };
    expect(actionDiff(a, b)).toEqual([["1", null], ["2", act("c")]]);
  });
});

describe("UndoStack", () => {
  it("fasst schnelle Änderungen zusammen und gibt den ältesten Stand zurück", () => {
    const u = new UndoStack<number>(3);
    u.push(1, 0);
    u.push(2, 100); // < 400 ms nach der letzten: gehört dazu
    u.push(3, 1000);
    expect(u.pop()).toBe(3);
    expect(u.pop()).toBe(1);
    expect(u.pop()).toBeUndefined();
  });

  it("behält höchstens die letzten N Stände", () => {
    const u = new UndoStack<number>(2);
    [1, 2, 3].forEach((v, i) => u.push(v, i * 1000));
    expect(u.size).toBe(2);
    expect(u.pop()).toBe(3);
    expect(u.pop()).toBe(2);
  });
});

describe("Sound umbenennen", () => {
  it("ändert die Beschriftung aller Tasten mit diesem Sound, sonst nichts", () => {
    const snd = (target: string, label: string): Action => ({ kind: "sound", target, args: "", label });
    const before = { "0": snd("s1", "alt"), "3.hold": snd("s1", "alt"), "4": snd("s2", "andere"), "5": act("s1") };
    const after = relabelSound(before, "s1", "neu");
    expect(after["0"].label).toBe("neu");
    expect(after["3.hold"].label).toBe("neu");
    expect(after["4"].label).toBe("andere");
    expect(after["5"].label).toBe(""); // Programm mit gleichem Ziel bleibt
    expect(before["0"].label).toBe("alt");
  });

  it("schreibt auch frühere Stände im Rückgängig-Stapel um", () => {
    const u = new UndoStack<number>();
    u.push(1, 0);
    u.push(2, 1000);
    u.rewrite((v) => v * 10);
    expect(u.pop()).toBe(20);
    expect(u.pop()).toBe(10);
  });
});
