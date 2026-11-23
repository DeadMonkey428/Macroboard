import { parseSlot } from "./keymap";
import type { Action, Sound } from "./store";

/** Suche (ohne Groß/Klein) und Sortierung für die Soundboard-Seite. "new" = neueste zuerst (Id ist ein Zeitstempel). */
export function filterSounds(sounds: Sound[], query: string, sort: "name" | "new"): Sound[] {
  const q = query.trim().toLocaleLowerCase("de");
  return sounds
    .filter((s) => s.name.toLocaleLowerCase("de").includes(q))
    .sort((a, b) => (sort === "name" ? a.name.localeCompare(b.name, "de") : b.id.localeCompare(a.id)));
}

/** Slots („3“, „3.hold“, „L3“), die diesen Sound spielen – sortiert nach Taste. */
export function keysFor(actions: Record<string, Action>, id: string): string[] {
  const key = (slot: string) => parseSlot(slot)?.key ?? 99;
  return Object.entries(actions)
    .filter(([, a]) => a.kind === "sound" && a.target === id)
    .map(([k]) => k)
    .sort((a, b) => key(a) - key(b) || a.localeCompare(b));
}
