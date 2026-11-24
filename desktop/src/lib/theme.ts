// Farbschema der App (nur Darstellung, je PC gemerkt). Werkstatt = ohne data-theme.
import { writable } from "svelte/store";

export const THEMES = [
  ["werkstatt", "Werkstatt", "#c4441a"],
  ["slate", "Slate", "#2563eb"],
  ["synth", "Synth", "#b8f04a"],
  ["cyber", "Cyber", "#fcee0a"],
  ["sunset", "Sunset", "#ff3d8b"],
] as const;
export type Theme = (typeof THEMES)[number][0];

function saved(): Theme {
  try {
    const t = localStorage.getItem("mb-theme");
    if (THEMES.some(([k]) => k === t)) return t as Theme;
  } catch {}
  return "werkstatt";
}

export const theme = writable<Theme>(saved());
theme.subscribe((t) => {
  if (t === "werkstatt") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.dataset.theme = t;
  try {
    localStorage.setItem("mb-theme", t);
  } catch {}
});
