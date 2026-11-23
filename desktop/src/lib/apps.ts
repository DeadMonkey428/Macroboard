import type { Action, PlainEntry as KeyEntry } from "./store";

export interface App {
  name: string;
  icon: string;
  target: string;
}

/** Vorgefertigte Ziele – Windows löst die Namen selbst auf (wie Win+R). */
export const APPS: App[] = [
  { name: "Rechner", icon: "🧮", target: "calc.exe" },
  { name: "Editor", icon: "📝", target: "notepad.exe" },
  { name: "Explorer", icon: "📁", target: "explorer.exe" },
  { name: "Task-Manager", icon: "📊", target: "taskmgr.exe" },
  { name: "Terminal", icon: "⌨", target: "wt.exe" },
  { name: "Paint", icon: "🎨", target: "mspaint.exe" },
  { name: "Einstellungen", icon: "⚙", target: "ms-settings:" },
  { name: "Browser", icon: "🌐", target: "https://www.google.com" },
];

const CALC_CONSUMER = 402; // alter Medien-Code „Rechner öffnen“ (Werksbelegung Taste 1)

/** Welches Preset gerade auf der Taste liegt (für die Markierung im Reiter). */
export function activeApp(entry: KeyEntry, action?: Action): App | undefined {
  if (entry.type === "consumer" && entry.code === CALC_CONSUMER) return APPS[0];
  if (entry.type !== "host" || !action) return undefined;
  return APPS.find((a) => a.target.toLowerCase() === action.target.trim().toLowerCase());
}

/** Gehört die Taste in den Reiter „Applikationen“? */
export function isAppEntry(entry: KeyEntry, action?: Action): boolean {
  if (isSoundKey(entry, action) || isMicKey(entry, action) || isMacroKey(entry, action)) return false;
  return entry.type === "host" || (entry.type === "consumer" && entry.code === CALC_CONSUMER);
}

/** Mikro stumm/an (Reiter „Medien“, Status-Licht vom PC)? */
export function isMicKey(entry: KeyEntry, action?: Action): boolean {
  return entry.type === "host" && action?.kind === "mic";
}

/** Makro (Reiter „Makro“)? */
export function isMacroKey(entry: KeyEntry, action?: Action): boolean {
  return entry.type === "host" && action?.kind === "macro";
}

/** Gehört die Taste in den Reiter „Sounds“? */
export function isSoundKey(entry: KeyEntry, action?: Action): boolean {
  return entry.type === "host" && action?.kind === "sound";
}
