// Echte Programm-Icons vom Backend (Windows-Shell), im Speicher zwischengespeichert.
import { invoke } from "@tauri-apps/api/core";

const cache = new Map<string, Promise<string | null>>();

/** Daten-URL (PNG) des Icons für einen Pfad, oder null (Webadresse, Datei weg, kein Icon). */
export function iconFor(path: string | undefined | null): Promise<string | null> {
  const p = path?.trim();
  if (!p || p.includes("://") || p.endsWith(":")) return Promise.resolve(null);
  let hit = cache.get(p);
  if (!hit) {
    hit = invoke<string | null>("get_icon", { path: p }).catch(() => null);
    cache.set(p, hit);
  }
  return hit;
}

/** Bild aus einer Daten-URL laden (für das OLED-Rendering im Canvas). */
export async function loadImage(url: string): Promise<HTMLImageElement> {
  const img = new Image();
  img.src = url;
  await img.decode();
  return img;
}
