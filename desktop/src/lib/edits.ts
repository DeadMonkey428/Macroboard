// Ganze Tasten bearbeiten (kopieren, tauschen, leeren) und Rückgängig – reine Logik ohne Store.
import { slotId, type Gesture, type Keymap, type Layer } from "./keymap";
import type { Action, KeyEntry } from "./store";

const GESTURES: Gesture[] = ["tap", "hold", "double"];

/** Eine Taste mit allen Gesten und ihren Aktionen. */
export interface Bundle {
  entry: KeyEntry;
  actions: Partial<Record<Gesture, Action>>;
}
export interface Mapped {
  map: Keymap;
  actions: Record<string, Action>;
}

export function keyBundle(map: Keymap, actions: Record<string, Action>, key: number, layer: Layer): Bundle {
  const entry = structuredClone((layer ? map.layer : map.keys)?.[key] ?? { type: "none" }) as KeyEntry;
  const out: Bundle["actions"] = {};
  for (const g of GESTURES) {
    const a = actions[slotId(key, layer, g)];
    if (a) out[g] = structuredClone(a);
  }
  return { entry, actions: out };
}

export function putBundle(map: Keymap, actions: Record<string, Action>, key: number, layer: Layer, b: Bundle): Mapped {
  const next: Keymap = structuredClone(map);
  if (layer && !next.layer) next.layer = Array.from({ length: 9 }, () => ({ type: "none" }));
  (layer ? next.layer! : next.keys)[key] = structuredClone(b.entry);
  const acts = { ...actions };
  for (const g of GESTURES) {
    const slot = slotId(key, layer, g);
    if (b.actions[g]) acts[slot] = structuredClone(b.actions[g]!);
    else delete acts[slot];
  }
  return { map: next, actions: acts };
}

export function swapKeys(map: Keymap, actions: Record<string, Action>, a: number, b: number, layer: Layer): Mapped {
  const ba = keyBundle(map, actions, a, layer);
  const bb = keyBundle(map, actions, b, layer);
  const r = putBundle(map, actions, a, layer, bb);
  return putBundle(r.map, r.actions, b, layer, ba);
}

export function clearKey(map: Keymap, actions: Record<string, Action>, key: number, layer: Layer): Mapped {
  return putBundle(map, actions, key, layer, { entry: { type: "none" }, actions: {} });
}

/** Slots, die sich von `from` nach `to` ändern; gelöschte als null. */
export function actionDiff(from: Record<string, Action>, to: Record<string, Action>): [string, Action | null][] {
  const slots = [...new Set([...Object.keys(from), ...Object.keys(to)])].sort();
  return slots.filter((s) => JSON.stringify(from[s] ?? null) !== JSON.stringify(to[s] ?? null)).map((s) => [s, to[s] ?? null]);
}

/** Neue Beschriftung für alle Tasten, die diesen Sound spielen. */
export function relabelSound(actions: Record<string, Action>, id: string, name: string): Record<string, Action> {
  return Object.fromEntries(Object.entries(actions).map(([k, a]) => [k, a.kind === "sound" && a.target === id ? { ...a, label: name } : a]));
}

/** Rückgängig-Stapel: Änderungen kurz hintereinander (ein Klick = mehrere Schreibvorgänge) zählen als eine. */
export class UndoStack<T> {
  private items: T[] = [];
  private last = -Infinity;
  constructor(private max = 50, private gap = 400) {}
  push(v: T, now = Date.now()) {
    // ponytail: zeitbasiert zusammengefasst – ein Tippfehler-Paar in 0,4 s wird ein Schritt
    if (now - this.last >= this.gap) {
      this.items.push(v);
      if (this.items.length > this.max) this.items.shift();
    }
    this.last = now;
  }
  /** Alle gemerkten Stände anpassen (z. B. neuer Sound-Name), damit Rückgängig ihn nicht zurückholt. */
  rewrite(f: (v: T) => T) {
    this.items = this.items.map(f);
  }
  pop(): T | undefined {
    this.last = -Infinity;
    return this.items.pop();
  }
  get size() {
    return this.items.length;
  }
}
