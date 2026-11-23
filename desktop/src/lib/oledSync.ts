// Erzeugt für jede Taste mit OLED ein 72×40-Bild aus ihrem „Gesicht“ und übergibt es an Rust
// (Rust speichert es und schickt es ans Board – auch später ohne Fenster).
import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";
import { keyFace } from "./labels";
import { iconFor } from "./icons";
import { toBase64 } from "./oled";
import type { AppState } from "./store";
import { autoDoc, normalizeDoc, type OledDoc } from "./oledDoc";
import { finish, renderBase } from "./oledRender";

/** Zuletzt erzeugtes Bild je Taste – für die Vorschau im Board-Abbild. */
export const oledPreview = writable<Record<number, Uint8Array>>({});

const sent = new Map<number, string>(); // Taste → Gesicht, für das zuletzt ein Bild geschickt wurde

// ponytail: Aufrufe nacheinander abarbeiten – sonst könnte ein langsamer älterer Durchlauf
// ein veraltetes Bild nach dem neuen schicken
let chain: Promise<void> = Promise.resolve();
export function syncOled(s: AppState | null, layout?: Map<string, string>): Promise<void> {
  chain = chain.then(() => run(s, layout)).catch((e) => console.error("OLED-Abgleich:", e));
  return chain;
}

async function run(s: AppState | null, layout?: Map<string, string>) {
  if (!s?.config || !s.displays?.length) return;
  for (const key of s.displays) {
    const entry = s.config.keys[key];
    const action = s.actions.keys[String(key)];
    const custom = s.oled_custom?.[String(key)];
    if (custom) {
      // Eigenes Design: Rust schickt es selbst; hier nur die Vorschau zeichnen
      const fp = "custom:" + JSON.stringify(custom);
      if (sent.get(key) === fp) continue;
      sent.set(key, fp);
      const doc = normalizeDoc(custom as Partial<OledDoc>);
      const base = await renderBase(doc, entry.type === "host" ? await iconFor(action?.target) : null);
      oledPreview.update((p) => ({ ...p, [key]: finish(base, doc).pages }));
      continue;
    }
    const face = keyFace(entry, action, layout);
    const fingerprint = JSON.stringify({ entry, action, face });
    if (sent.get(key) === fingerprint) continue;
    sent.set(key, fingerprint);
    const doc = autoDoc(key, entry.type, face.icon, face.text);
    const base = await renderBase(doc, entry.type === "host" ? await iconFor(action?.target) : null);
    const bytes = finish(base, doc).pages;
    oledPreview.update((p) => ({ ...p, [key]: bytes }));
    await invoke("set_oled_icon", { key, entry, action: action ?? null, data: toBase64(bytes) });
  }
}
