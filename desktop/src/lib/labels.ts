import { activeApp } from "./apps";
import { CONSUMER, comboLabel } from "./keys";
import type { Action, PlainEntry } from "./store";

export interface Face {
  icon: string;
  text: string;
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
      return action?.target.includes("://") ? "globe" : "rocket";
    default:
      return "none";
  }
}
