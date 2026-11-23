// Ansicht des Zustands, der im Rust-Backend lebt. Keine eigene Speicher-Logik hier.
import { get, writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Leds } from "./leds";
import { describeAction, pushLog, type LogEntry } from "./testLog";

export type KeyEntry =
  | { type: "none" }
  | { type: "combo"; codes: number[] }
  | { type: "consumer"; code: number }
  | { type: "host" };

export interface Config {
  keys: KeyEntry[];
  leds: Leds;
}

export interface Sound {
  id: string;
  name: string;
  file: string;
  volume: number;
}

export interface Action {
  /** open = Programm/Datei/URL öffnen, sound = Sound aus der Bibliothek abspielen (target = Sound-ID) */
  kind: "open" | "sound" | "mic";
  target: string;
  args: string;
  label: string;
}

export interface AppState {
  connection: "searching" | "connected" | "too_old" | "lost";
  port: string | null;
  fw: string | null;
  time_ms_at: [number, number] | null;
  config: Config | null;
  actions: { keys: Record<string, Action> };
  dirty: boolean;
  last_error: string | null;
  /** Tasten mit OLED (Protokoll v3) */
  displays: number[];
  update_mode: boolean;
  /** konfigurierte OLED-Plätze (Protokoll v4) */
  oled_slots: number[];
  proto: number | null;
  /** eigene OLED-Designs: Dokument + die ans Board gesendeten Pixel (Base64) */
  oled_custom: Record<string, { doc: unknown; data: string }>;
  /** Test-Modus (Protokoll v5): Board tippt nichts, App startet nichts */
  test_mode: boolean;
  /** Soundboard-Bibliothek */
  sounds: { sounds: Sound[]; master: number };
  /** Windows: Mikro/Lautsprecher stumm? (null = unbekannt) */
  audio: { mic: boolean | null; speaker: boolean | null };
  /** Status-Licht je Taste (liegt über allen Effekten) */
  status_leds: ([number, number, number] | null)[];
}

export const appState = writable<AppState | null>(null);
export const pressedKeys = writable<boolean[]>(Array(9).fill(false));
/** Date.now() des letzten Loslassens je Taste (0 = nie) – Druck-Effekte klingen ab da aus (Vorschau) */
export const releasedAt = writable<number[]>(Array(9).fill(0));
export const lastError = writable<string | null>(null);
/** Taste, deren OLED-Editor gerade offen ist (null = zu) */
export const oledEditor = writable<number | null>(null);
/** KeyboardEvent.code → Beschriftung im Tastaturlayout des PCs (WebView2 kennt getLayoutMap) */
export const keyLayout = writable<Map<string, string> | undefined>(undefined);
/** Test-Modus: simulierte Aktionen, neueste zuerst */
export const testLog = writable<LogEntry[]>([]);

export async function init() {
  await listen<AppState>("state", (e) => appState.set(e.payload));
  await listen<{ key: number; down: boolean }>("key", (e) => {
    const { key, down } = e.payload;
    pressedKeys.update((p) => p.map((v, i) => (i === key ? down : v)));
    if (!down) releasedAt.update((p) => p.map((v, i) => (i === key ? Date.now() : v)));
    const s = get(appState);
    if (down && s?.test_mode && s.config) {
      const text = describeAction(s.config.keys[key], s.actions.keys[String(key)], get(keyLayout));
      const time = new Date().toLocaleTimeString("de-CH");
      testLog.update((l) => pushLog(l, { time, key, text }));
    }
  });
  await listen<string>("error", (e) => lastError.set(e.payload));
  appState.set(await invoke<AppState>("get_state"));
  try {
    const kb = (navigator as unknown as { keyboard?: { getLayoutMap(): Promise<Map<string, string>> } }).keyboard;
    keyLayout.set(kb ? new Map(await kb.getLayoutMap()) : undefined);
  } catch {
    keyLayout.set(undefined);
  }
}

/** Config ändern: sofort lokal anzeigen, Rust schickt gedrosselt ans Board und speichert nach 2 s. */
export function updateConfig(change: (c: Config) => void) {
  const s = get(appState);
  if (!s?.config) return;
  const config = structuredClone(s.config);
  change(config);
  appState.set({ ...s, config, dirty: true });
  invoke("set_config", { config });
}

export function setAction(key: number, action: Action | null) {
  return invoke("set_action", { key, action }).catch((e) => lastError.set(String(e)));
}
