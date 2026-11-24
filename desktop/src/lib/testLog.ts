// Test-Modus: Board tippt nichts, App startet nichts – stattdessen eine Liste, was passiert wäre.
import { keyFace } from "./labels";
import type { Action, PlainEntry } from "./store";

export interface LogEntry {
  time: string;
  key: number;
  text: string;
}

/** Was ein Druck auf diese Taste ausgelöst hätte, in Worten. */
export function describeAction(entry: PlainEntry, action?: Action, layout?: Map<string, string>): string {
  const { text } = keyFace(entry, action, layout);
  switch (entry.type) {
    case "combo":
      return `${text} tippen`;
    case "consumer":
      return text;
    case "layer":
      return "Ebene 2 (solange gehalten)";
    case "host":
      if (action?.kind === "macro") return `Makro „${text}“ abspielen`;
      if (action?.kind === "sound") return `Sound „${text}“ abspielen`;
      if (action?.kind === "mic") return "Mikro stumm/an umschalten";
      if (action?.kind === "toggle") return `Umschalten: ${action.states?.map((x) => x.label).join(" ↔ ") ?? ""}`;
      if (action?.kind === "text") return `Text „${text}“ tippen`;
      if (action?.kind === "web") return `${text} öffnen`;
      if (action?.kind === "system") return text;
      return action?.target ? `${text} öffnen` : "kein Programm gewählt";
    default:
      return "nicht belegt";
  }
}

export function pushLog<T>(log: T[], entry: T, max = 20): T[] {
  return [entry, ...log].slice(0, max);
}
