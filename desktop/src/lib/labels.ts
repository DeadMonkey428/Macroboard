import { activeApp } from "./apps";
import { CONSUMER, comboLabel } from "./keys";
import type { Action, PlainEntry } from "./store";

export interface Face {
  icon: string;
  text: string;
}

/** System-Tasten: [ID, Name, Glyph, Emoji fürs OLED] */
export const SYSTEM: [string, string, string, string][] = [
  ["lock", "Sperren", "lock", "🔒"],
  ["sleep", "Energie sparen", "moon", "🌙"],
  ["desktop", "Desktop zeigen", "grid", "🖥"],
  ["taskmgr", "Task-Manager", "window", "📊"],
  ["screenoff", "Bildschirm aus", "power", "⏻"],
];

/** Hostname ohne „www.“; ohne Schema wird https angenommen. */
export function hostOf(url: string): string {
  const u = url.trim();
  try {
    return new URL(u.includes("://") ? u : `https://${u}`).hostname.replace(/^www\./, "");
  } catch {
    return u;
  }
}

/** Kurzform für die Taste: ganze Wörter bis 12 Zeichen, dann „…“. */
function short(t: string): string {
  const s = t.replace(/\s+/g, " ").trim();
  if (s.length <= 14) return s;
  let out = "";
  for (const w of s.split(" ")) {
    if ((out ? out.length + 1 : 0) + w.length > 12) break;
    out = out ? `${out} ${w}` : w;
  }
  return `${out || s.slice(0, 12)} …`;
}

const CONSUMER_ICON: Record<number, string> = { 233: "🔊", 234: "🔉", 226: "🔇", 205: "⏯", 181: "⏭", 182: "⏮", 402: "🧮" };

/** Was auf einer Taste im Board-Abbild steht. */
export function keyFace(entry: PlainEntry, action?: Action, layout?: Map<string, string>): Face {
  switch (entry.type) {
    case "combo":
      return { icon: "⌨", text: comboLabel(entry.codes, layout) };
    case "consumer":
      return { icon: CONSUMER_ICON[entry.code] ?? "🎵", text: CONSUMER[entry.code] ?? `Medien ${entry.code}` };
    case "layer":
      return { icon: "⇧", text: "Ebene 2" };
    case "host": {
      if (action?.kind === "macro") return { icon: "🧩", text: action.label || "Makro" };
      if (action?.kind === "sound") return { icon: "🔊", text: action.label || "Sound" };
      if (action?.kind === "mic") return { icon: "🎤", text: "Mikro" };
      if (action?.kind === "toggle") return { icon: "🔁", text: action.label || action.states?.[0]?.label || "Umschalten" };
      if (action?.kind === "text") return { icon: "💬", text: action.label || short(action.target) || "Text" };
      if (action?.kind === "web") return { icon: "🌐", text: action.label || hostOf(action.target) || "Webseite" };
      if (action?.kind === "system") {
        const s = SYSTEM.find(([id]) => id === action.target);
        return { icon: s?.[3] ?? "⚙", text: action.label || s?.[1] || "System" };
      }
      if (!action?.target) return { icon: "🚀", text: "Programm wählen" };
      const app = activeApp(entry, action);
      if (app) return { icon: app.icon, text: action.label || app.name };
      const url = action.target.includes("://");
      const icon = url ? "🌐" : "🚀";
      if (action.label) return { icon, text: action.label };
      if (url) {
        try {
          return { icon, text: new URL(action.target).hostname };
        } catch {
          return { icon, text: action.target };
        }
      }
      // Store-App: shell:AppsFolder\Herausgeber.AppName_hash!App → „AppName“
      const store = /^shell:AppsFolder\\([^\\]*?)_[a-z0-9]+!/i.exec(action.target);
      if (store) return { icon, text: store[1].split(".").pop() || store[1] };
      const file = action.target.split(/[\\/]/).filter(Boolean).pop() ?? action.target;
      return { icon, text: file.replace(/\.[^.]+$/, "") };
    }
    default:
      return { icon: "", text: "—" };
  }
}

const CONSUMER_GLYPH: Record<number, string> = { 233: "volup", 234: "voldown", 226: "mute", 205: "playpause", 181: "next", 182: "prev", 402: "rocket" };

/** SVG-Icon (Name im Sprite, Icon.svelte) für eine Taste im Board-Abbild und im Editor. */
export function keyGlyph(entry: PlainEntry, action?: Action): string {
  switch (entry.type) {
    case "combo":
      return "kbd";
    case "consumer":
      return CONSUMER_GLYPH[entry.code] ?? "vol";
    case "layer":
      return "layer";
    case "host":
      if (action?.kind === "sound") return "music";
      if (action?.kind === "mic") return "mic";
      if (action?.kind === "macro") return "macro";
      if (action?.kind === "text") return "text";
      if (action?.kind === "toggle") return "toggle";
      if (action?.kind === "web") return "globe";
      if (action?.kind === "system") return SYSTEM.find(([id]) => id === action.target)?.[2] ?? "power";
      return action?.target.includes("://") ? "globe" : "rocket";
    default:
      return "none";
  }
}

/** Zustand einer Umschalt-Taste: Mikrofon = Windows-Zustand, sonst das Gedächtnis der App; null = keine/unbekannt. */
export function toggleOn(
  s: { audio: { mic: boolean | null; speaker?: boolean | null }; toggles?: Record<string, boolean> },
  slot: string,
  action?: Action,
): boolean | null {
  if (action?.kind !== "toggle") return null;
  if (action.target === "mic") return s.audio.mic;
  return s.toggles?.[slot] ?? false;
}
