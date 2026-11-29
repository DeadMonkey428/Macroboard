// Ansicht des Zustands, der im Rust-Backend lebt. Keine eigene Speicher-Logik hier.
import { derived, get, writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Leds } from "./leds";
import { entryAt, parseSlot, slotId, withEntry, type Gesture, type Keymap, type Layer } from "./keymap";
import { describeAction, pushLog, type LogEntry } from "./testLog";
import { UndoStack, actionDiff, clearKey, keyBundle, putBundle, relabelSound, swapKeys, type Bundle, type Mapped } from "./edits";

/** Eintrag ohne Gesten. layer = Ebene 2, solange gehalten (v8). */
export type PlainEntry =
  | { type: "none" }
  | { type: "combo"; codes: number[] }
  | { type: "consumer"; code: number }
  | { type: "host" }
  | { type: "layer" };

/** Eintrag einer Taste: Tippen plus optional Halten/Doppelt (v8). */
export type KeyEntry = PlainEntry & { hold?: PlainEntry; double?: PlainEntry };

export interface Config {
  keys: KeyEntry[];
  /** Ebene 2 (v8; ältere Firmware liefert sie nicht) */
  layer?: KeyEntry[];
  leds: Leds;
}

export type Step = { keys: number[] } | { text: string } | { wait: number };

export interface Profile {
  id: string;
  name: string;
  /** exe-Dateinamen, klein */
  exes: string[];
  config: Keymap;
  actions: { keys: Record<string, Action> };
}

export interface Sound {
  id: string;
  name: string;
  file: string;
  volume: number;
}

export interface Action {
  /** open = Programm/Datei/URL öffnen, sound = Sound aus der Bibliothek abspielen (target = Sound-ID), macro = Schritte */
  kind: "open" | "sound" | "mic" | "macro" | "text" | "web" | "system" | "toggle";
  target: string;
  args: string;
  label: string;
  steps?: Step[];
  /** Umschalt-Taste: Zustand A und B */
  states?: ToggleState[];
}
export interface ToggleState {
  label: string;
  color: [number, number, number];
}

export interface AppState {
  connection: "searching" | "connected" | "too_old" | "lost";
  port: string | null;
  fw: string | null;
  time_ms_at: [number, number] | null;
  music_mixer_effect: string | null;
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
  sounds: { sounds: Sound[]; master: number; mirror?: string | null };
  /** Windows: Mikro/Lautsprecher stumm? (null = unbekannt) */
  audio: { mic: boolean | null; speaker: boolean | null; volume?: number | null; music_bands?: [number, number, number, number] | null; kick_beat?: number; bass_beat?: number; melody_beat?: number; music_section?: number; kickroll_active?: boolean };
  /** Status-Licht je Taste (liegt über allen Effekten) */
  status_leds: ([number, number, number] | null)[];
  /** Programm-Profile (v8) und das gerade am Board geltende */
  profiles: Profile[];
  active_profile: string | null;
  /** zuletzt aktives fremdes Programm (exe) */
  last_exe: string | null;
  /** Live-Anzeige je OLED-Taste (v8) */
  oled_live: Record<string, LiveWidget>;
  /** Umschalt-Tasten mit Tasten-Kombination: Zustand B aktiv? (je Slot) */
  toggles: Record<string, boolean>;
  /** Ruhezustand: Einstellungen und ob das Board gerade schläft */
  prefs: { sleep_lock: boolean; idle_min: number; music_leds: boolean; music_source: "kick" | "bass" | "kick_bass" | "melody"; music_auto_colors: boolean; music_sensitivity: 1 | 2 | 3; music_mixer: boolean; music_flash_color: [number, number, number]; music_rest_color: [number, number, number] };
  asleep: boolean;
  /** Profil fest eingestellt (Tray): null = automatisch, "" = Standard, sonst Profil-ID */
  profile_pin: string | null;
}

export type LiveWidget = "clock" | "cpu" | "volume" | "song";
/** Live-Bild, das ein Display gerade zeigt (Seitenformat); fehlt = gespeichertes Icon */
export const oledLive = writable<Record<number, Uint8Array>>({});

export const appState = writable<AppState | null>(null);
/** Was gerade bearbeitet wird: Profil (null = Standard), Ebene, Geste. */
export const view = writable<{ profile: string | null; layer: Layer; gesture: Gesture }>({ profile: null, layer: 0, gesture: "tap" });

const STANDARD = { profile: null, layer: 0, gesture: "tap" } as const;
/** Ansicht, die wirklich gilt: unter Firmware 0.11 (v8) gibt es nur Standard / Ebene 1 / Tippen. */
function effective(s: AppState | null, v: { profile: string | null; layer: Layer; gesture: Gesture }) {
  return (s?.proto ?? 0) >= 8 ? v : STANDARD;
}

/** Belegung + Aktionen der bearbeiteten Ansicht. */
export const current = derived([appState, view], ([s, raw]) => {
  const v = effective(s, raw);
  const profile = s?.profiles?.find((p) => p.id === v.profile) ?? null;
  const map: Keymap = profile ? profile.config : (s?.config ?? { keys: [] });
  const actions = profile ? profile.actions.keys : (s?.actions.keys ?? {});
  return {
    ...v,
    profile,
    map,
    entry: (i: number) => entryAt(map, i, v.layer, v.gesture),
    action: (i: number): Action | undefined => actions[slotId(i, v.layer, v.gesture)],
  };
});

/** Belegung + Aktionen, die gerade am Board gelten (aktives Profil oder Standard). */
export function activeMap(s: AppState): { map: Keymap; actions: Record<string, Action> } {
  const p = s.profiles?.find((x) => x.id === s.active_profile);
  return p ? { map: p.config, actions: p.actions.keys } : { map: s.config ?? { keys: [] }, actions: s.actions.keys };
}

/** Neues Profil sofort lokal anlegen (die Ansicht kann gleich darauf wechseln) und speichern. */
export function addProfile(p: Profile) {
  const s = get(appState);
  if (s) appState.set({ ...s, profiles: [...(s.profiles ?? []), p] });
  return invoke("save_profile", { profile: p }).catch((e) => lastError.set(String(e)));
}

/** Profil sofort lokal ändern (zwei Änderungen direkt nacheinander dürfen sich nicht überschreiben) und speichern. */
export function editProfile(id: string, change: (p: Profile) => void) {
  const s = get(appState);
  const old = s?.profiles?.find((p) => p.id === id);
  if (!s || !old) return;
  const p = structuredClone(old);
  change(p);
  appState.set({ ...s, profiles: s.profiles.map((x) => (x.id === id ? p : x)) });
  return invoke("save_profile", { profile: p }).catch((e) => lastError.set(String(e)));
}

// --- Rückgängig, ganze Tasten, Kurzmeldung ---
interface Snap extends Mapped {
  profile: string | null;
}
const undoStack = new UndoStack<Snap>();
export const canUndo = writable(false);
/** Kopierte Taste (Strg+C / Menü „Kopieren“) */
export const keyClip = writable<Bundle | null>(null);
/** Kurzmeldung unten mit „Rückgängig“ */
export const snack = writable<string | null>(null);
let snackTimer: ReturnType<typeof setTimeout> | undefined;
export function notify(msg: string) {
  snack.set(msg);
  clearTimeout(snackTimer);
  snackTimer = setTimeout(() => snack.set(null), 4000);
}

/** Belegung der bearbeiteten Ansicht (Standard oder Profil), Ebene 1 und 2 mit allen Aktionen. */
function snapshot(): Snap | null {
  const s = get(appState);
  if (!s?.config) return null;
  const v = effective(s, get(view));
  const p = v.profile ? s.profiles.find((x) => x.id === v.profile) : null;
  return structuredClone(
    p
      ? { profile: p.id, map: p.config, actions: p.actions.keys }
      : { profile: null, map: { keys: s.config.keys, layer: s.config.layer }, actions: s.actions.keys },
  );
}
function remember() {
  const snap = snapshot();
  if (!snap) return;
  undoStack.push(snap);
  canUndo.set(true);
}
function writeMapped(profile: string | null, m: Mapped) {
  if (profile)
    return editProfile(profile, (p) => {
      p.config = m.map;
      p.actions.keys = m.actions;
    });
  const s = get(appState);
  if (!s) return;
  const before = s.actions.keys;
  updateConfig((c) => {
    c.keys = m.map.keys;
    if (m.map.layer) c.layer = m.map.layer;
  });
  const now = get(appState);
  if (now) appState.set({ ...now, actions: { keys: m.actions } }); // sofort zeigen, Rust bestätigt gleich
  for (const [slot, a] of actionDiff(before, m.actions)) setAction(slot, a);
}
/** Ganze Belegung der bearbeiteten Ansicht ändern (Ebene = die angezeigte), mit Rückgängig. */
function editKeys(change: (m: Mapped, layer: Layer) => Mapped) {
  const snap = snapshot();
  if (!snap) return;
  remember();
  writeMapped(snap.profile, change({ map: snap.map, actions: snap.actions }, effective(get(appState), get(view)).layer));
}

/** Sound umbenannt: Tasten in Standard und allen Profilen zeigen den neuen Namen, auch nach Rückgängig. */
export function relabelSoundEverywhere(id: string, name: string) {
  const s = get(appState);
  if (!s) return;
  for (const [slot, a] of actionDiff(s.actions.keys, relabelSound(s.actions.keys, id, name))) setAction(slot, a);
  for (const p of s.profiles ?? []) {
    const next = relabelSound(p.actions.keys, id, name);
    if (actionDiff(p.actions.keys, next).length) editProfile(p.id, (x) => (x.actions.keys = next));
  }
  undoStack.rewrite((snap) => ({ ...snap, actions: relabelSound(snap.actions, id, name) }));
}

export function undo() {
  const snap = undoStack.pop();
  canUndo.set(undoStack.size > 0);
  if (!snap) return;
  if (snap.profile && !get(appState)?.profiles.some((p) => p.id === snap.profile)) return; // Profil inzwischen gelöscht
  writeMapped(snap.profile, snap);
}
export function copyKey(i: number) {
  const snap = snapshot();
  if (!snap) return;
  keyClip.set(keyBundle(snap.map, snap.actions, i, effective(get(appState), get(view)).layer));
  notify(`Taste ${i + 1} kopiert`);
}
export function pasteKey(i: number) {
  const clip = get(keyClip);
  if (!clip) return;
  if (clip.entry.type === "layer" && effective(get(appState), get(view)).layer === 1)
    return lastError.set("Eine Ebene-2-Taste gibt es nur auf Ebene 1.");
  editKeys((m, l) => putBundle(m.map, m.actions, i, l, clip));
  notify(`In Taste ${i + 1} eingefügt`);
}
export function swapKey(a: number, b: number) {
  if (a === b) return;
  editKeys((m, l) => swapKeys(m.map, m.actions, a, b, l));
  notify(`Taste ${a + 1} und ${b + 1} getauscht`);
}
export function copyKeyTo(from: number, to: number) {
  const snap = snapshot();
  if (!snap || from === to) return;
  const l = effective(get(appState), get(view)).layer;
  const b = keyBundle(snap.map, snap.actions, from, l);
  editKeys((m) => putBundle(m.map, m.actions, to, l, b));
  notify(`Taste ${from + 1} nach ${to + 1} kopiert`);
}
export function clearKeyAt(i: number) {
  editKeys((m, l) => clearKey(m.map, m.actions, i, l));
  notify(`Taste ${i + 1} geleert`);
}

/** Eintrag der Taste in der bearbeiteten Ansicht setzen. */
export function setSlot(i: number, e: PlainEntry) {
  remember();
  const v = effective(get(appState), get(view));
  if (v.profile) return editProfile(v.profile, (p) => (p.config = withEntry(p.config, i, v.layer, v.gesture, e)));
  updateConfig((c) => Object.assign(c, withEntry(c, i, v.layer, v.gesture, e)));
}

/** Aktion der Taste in der bearbeiteten Ansicht setzen/löschen. */
export function setSlotAction(i: number, a: Action | null) {
  remember();
  const v = effective(get(appState), get(view));
  const slot = slotId(i, v.layer, v.gesture);
  if (v.profile)
    return editProfile(v.profile, (p) => {
      if (a) p.actions.keys[slot] = a;
      else delete p.actions.keys[slot];
    });
  return setAction(slot, a);
}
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
  const log = (slot: string) => {
    const s = get(appState);
    const p = parseSlot(slot);
    if (!s?.test_mode || !s.config || !p) return;
    const { map, actions } = activeMap(s);
    const text = describeAction(entryAt(map, p.key, p.layer, p.gesture), actions[slot], get(keyLayout));
    const time = new Date().toLocaleTimeString("de-CH");
    testLog.update((l) => pushLog(l, { time, key: p.key, text }));
  };
  await listen<{ key: number; down: boolean }>("key", (e) => {
    const { key, down } = e.payload;
    pressedKeys.update((p) => p.map((v, i) => (i === key ? down : v)));
    if (!down) releasedAt.update((p) => p.map((v, i) => (i === key ? Date.now() : v)));
    if (down && (get(appState)?.proto ?? 0) < 8) log(String(key)); // ab v8 meldet das Board die Geste
  });
  await listen<{ id: string; type: string }>("fire", (e) => log(e.payload.id));
  await listen<string>("error", (e) => lastError.set(e.payload));
  await listen<{ key: number; data: string | null }>("oled_live", ({ payload: { key, data } }) =>
    oledLive.update((m) => {
      const next = { ...m };
      if (data) next[key] = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      else delete next[key];
      return next;
    }),
  );
  appState.set(await invoke<AppState>("get_state"));
  const live = await invoke<Record<string, string>>("live_images");
  oledLive.set(Object.fromEntries(Object.entries(live).map(([k, d]) => [Number(k), Uint8Array.from(atob(d), (c) => c.charCodeAt(0))])));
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

/** Aktion der Standard-Belegung für einen Slot („3“, „3.hold“, „L3“). */
export function setAction(slot: string, action: Action | null) {
  return invoke("set_action", { slot, action }).catch((e) => lastError.set(String(e)));
}
