// Belegung (Protokoll v8): Ebene 1/2 × Tippen/Halten/Doppelt. Slot-IDs wie das Board: 3, 3.hold, L3.double.
import type { KeyEntry, PlainEntry } from "./store";

export type Gesture = "tap" | "hold" | "double";
export type Layer = 0 | 1;
export interface Keymap {
  keys: KeyEntry[];
  layer?: KeyEntry[];
}

const NONE: PlainEntry = { type: "none" };

export function slotId(key: number, layer: Layer, gesture: Gesture): string {
  return (layer ? "L" : "") + key + (gesture === "tap" ? "" : "." + gesture);
}

export function parseSlot(id: string): { key: number; layer: Layer; gesture: Gesture } | null {
  const m = /^(L?)([0-8])(?:\.(hold|double))?$/.exec(id);
  return m ? { key: Number(m[2]), layer: m[1] ? 1 : 0, gesture: (m[3] as Gesture) ?? "tap" } : null;
}

/** Kurzname für Abzeichen: „T4“, „T1 E2 lang“, „T3 2×“. */
export function slotLabel(id: string): string {
  const s = parseSlot(id);
  if (!s) return id;
  return `T${s.key + 1}${s.layer ? " E2" : ""}${s.gesture === "hold" ? " lang" : s.gesture === "double" ? " 2×" : ""}`;
}

/** Der schlichte Eintrag, den diese Taste in dieser Ansicht auslöst. */
export function entryAt(map: Keymap, key: number, layer: Layer, gesture: Gesture): PlainEntry {
  const e = (layer ? map.layer : map.keys)?.[key];
  if (!e) return NONE;
  if (gesture !== "tap") return e[gesture] ?? NONE;
  const { hold: _h, double: _d, ...plain } = e;
  return plain as PlainEntry;
}

/** Neue Belegung mit `entry` an dieser Stelle; die übrigen Gesten der Taste bleiben, leere Gesten fallen weg. */
export function withEntry(map: Keymap, key: number, layer: Layer, gesture: Gesture, entry: PlainEntry): Keymap {
  const next: Keymap = structuredClone(map);
  if (layer && !next.layer) next.layer = Array.from({ length: 9 }, () => ({ ...NONE }));
  const list = (layer ? next.layer : next.keys) as KeyEntry[];
  const old = list[key] ?? NONE;
  let e: KeyEntry;
  if (gesture === "tap") {
    // Ebenen-Taste ohne Gesten (Firmware verwirft sie: verzögertes Tippen hielte Ebene 2 nur 0 ms)
    e = entry.type === "layer" ? { ...entry } : { ...entry, ...(old.hold && { hold: old.hold }), ...(old.double && { double: old.double }) };
  } else if (old.type === "layer") {
    e = old;
  } else {
    e = { ...old };
    if (entry.type === "none") delete e[gesture];
    else e[gesture] = entry;
  }
  list[key] = e;
  return next;
}
