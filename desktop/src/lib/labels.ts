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
