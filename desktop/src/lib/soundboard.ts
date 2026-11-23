import type { Action, Sound } from "./store";

/** Suche (ohne Groß/Klein) und Sortierung für die Soundboard-Seite. "new" = neueste zuerst (Id ist ein Zeitstempel). */
export function filterSounds(sounds: Sound[], query: string, sort: "name" | "new"): Sound[] {
  const q = query.trim().toLocaleLowerCase("de");
  return sounds
    .filter((s) => s.name.toLocaleLowerCase("de").includes(q))
    .sort((a, b) => (sort === "name" ? a.name.localeCompare(b.name, "de") : b.id.localeCompare(a.id)));
}

/** Tasten (0-basiert, aufsteigend), die diesen Sound abspielen. */
export function keysFor(actions: Record<string, Action>, id: string): number[] {
  return Object.entries(actions)
    .filter(([, a]) => a.kind === "sound" && a.target === id)
    .map(([k]) => Number(k))
    .sort((a, b) => a - b);
}
