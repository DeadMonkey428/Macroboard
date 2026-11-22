<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { appState, keyLayout, lastError } from "$lib/store";
  import { keyFace } from "$lib/labels";
  import { iconFor } from "$lib/icons";
  import { H, W, toBase64 } from "$lib/oled";
  import { PIXELS, decodePaint, encodePaint, normalizeDoc, type OledDoc } from "$lib/oledDoc";
  import { finish, renderBase } from "$lib/oledRender";
  import IconPicker from "./IconPicker.svelte";

  let { index, onclose }: { index: number; onclose: () => void } = $props();
  const ZOOM = 8;

  const entry = $derived($appState?.config?.keys[index] ?? { type: "none" as const });
  const action = $derived($appState?.actions.keys[String(index)]);
  let appIcon: string | null = $state(null);

  /** Startdokument: eigenes Design, sonst aus dem automatischen Bild abgeleitet. */
  function initialDoc(): OledDoc {
    const custom = $appState?.oled_custom?.[index];
    if (custom) return normalizeDoc(custom as Partial<OledDoc>);
    const face = keyFace(entry, action, $keyLayout);
    const text = entry.type === "none" ? String(index + 1) : face.text;
    const icon = entry.type === "host" ? { kind: "app" as const } : face.icon ? { kind: "emoji" as const, char: face.icon } : null;
    return normalizeDoc({ icon, iconX: 0, iconY: 0, iconSize: 40, text, textSize: 11, align: icon ? "left" : "center" });
  }

  let doc: OledDoc = $state(initialDoc());
  let base: Uint8Array = $state(new Uint8Array(PIXELS)); // Icon + Text, ohne Pixel-Änderungen
  let paint: Uint8Array = $state(decodePaint(doc.paint));
  let tool: "pen" | "eraser" = $state("pen");
  let picking = $state(false);
  let canvas: HTMLCanvasElement;

  onMount(() => {
    iconFor(action?.target).then((u) => (appIcon = u));
  });

  // Basisbild neu zeichnen, wenn sich Icon/Text/Position ändern (nicht bei Pixel-Änderungen)
  const layout = $derived(JSON.stringify({ ...doc, paint: "", invert: false }) + appIcon);
  $effect(() => {
    layout;
    renderBase(doc, appIcon).then((b) => (base = b));
  });

  const result = $derived(finish(base, { ...doc, paint: encodePaint(paint) }));

  // Vergrößerte Ansicht mit Pixelraster
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const { bits } = result;
    ctx.fillStyle = "#05070b";
    ctx.fillRect(0, 0, W * ZOOM, H * ZOOM);
    ctx.fillStyle = "#bfe3ff";
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (bits[y * W + x]) ctx.fillRect(x * ZOOM, y * ZOOM, ZOOM - 1, ZOOM - 1);
  });

  // --- Pixel-Werkzeuge ---
  let drawing = false;
  function paintAt(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * W);
    const y = Math.floor(((e.clientY - r.top) / r.height) * H);
    if (x < 0 || y < 0 || x >= W || y >= H) return;
    const wantOn = tool === "pen";
    // Stift wirkt auf das Sichtbare: bei invertiertem Bild intern umgekehrt
    const value = wantOn !== doc.invert ? 1 : 2;
    if (paint[y * W + x] !== value) {
      const next = paint.slice();
      next[y * W + x] = value;
      paint = next;
    }
  }
  const down = (e: PointerEvent) => { drawing = true; canvas.setPointerCapture(e.pointerId); paintAt(e); };
  const move = (e: PointerEvent) => drawing && paintAt(e);
  const up = () => (drawing = false);

  // --- Bild importieren ---
  function importImage(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => (doc.icon = { kind: "image", dataUrl: String(reader.result) });
    reader.readAsDataURL(file);
  }

  async function save() {
    try {
      const finalDoc = { ...doc, paint: encodePaint(paint) };
      await invoke("set_oled_custom", { key: index, doc: finalDoc, data: toBase64(result.pages) });
      onclose();
    } catch (e) {
      lastError.set(String(e));
    }
  }
  async function resetAuto() {
    await invoke("set_oled_custom", { key: index, doc: null, data: null });
    onclose();
  }
</script>

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog">
    <header>
      <h2>OLED – Taste {index + 1}</h2>
      <button onclick={onclose}>✕</button>
    </header>

    <div class="body">
      <div class="left">
        <canvas bind:this={canvas} width={W * ZOOM} height={H * ZOOM}
          onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}></canvas>
        <div class="tools">
          <button class:active={tool === "pen"} onclick={() => (tool = "pen")}>✏️ Stift</button>
          <button class:active={tool === "eraser"} onclick={() => (tool = "eraser")}>🧽 Radierer</button>
          <button class:active={doc.invert} onclick={() => (doc.invert = !doc.invert)}>◐ Invertieren</button>
          <button onclick={() => (paint = new Uint8Array(PIXELS))}>Pixel-Änderungen löschen</button>
        </div>
        <p class="hint">Originalgröße:</p>
        <img class="actual" alt="" src={(() => {
          const c = document.createElement("canvas"); c.width = W; c.height = H;
          const x = c.getContext("2d")!; const img = x.createImageData(W, H);
          result.bits.forEach((b, i) => img.data.set(b ? [190, 225, 255, 255] : [5, 7, 11, 255], i * 4));
          x.putImageData(img, 0, 0); return c.toDataURL();
        })()} />
      </div>

      <div class="right">
        <section>
          <h3>Icon</h3>
          <div class="seg">
            <button class:active={doc.icon?.kind === "lucide"} onclick={() => (picking = !picking)}>📚 Bibliothek</button>
            <button class:active={doc.icon?.kind === "app"} disabled={!appIcon} onclick={() => (doc.icon = { kind: "app" })}>🚀 Programm</button>
            <label class="btn">🖼 Bild…<input type="file" accept="image/*" onchange={importImage} hidden /></label>
            <button class:active={!doc.icon} onclick={() => (doc.icon = null)}>Kein</button>
          </div>
          {#if picking}
            <IconPicker selected={doc.icon?.kind === "lucide" ? doc.icon.name : ""}
              onpick={(name) => { doc.icon = { kind: "lucide", name }; picking = false; }} />
          {/if}
          <div class="row">
            <span>Emoji</span>
            <input type="text" maxlength="4" placeholder="🎧" value={doc.icon?.kind === "emoji" ? doc.icon.char : ""}
              oninput={(e) => (doc.icon = e.currentTarget.value ? { kind: "emoji", char: e.currentTarget.value } : null)} />
          </div>
          <label>Größe <input type="range" min="8" max="40" bind:value={doc.iconSize} /></label>
          <label>Links/rechts <input type="range" min="-20" max={W} bind:value={doc.iconX} /></label>
          <label>Oben/unten <input type="range" min="-20" max={H} bind:value={doc.iconY} /></label>
        </section>

        <section>
          <h3>Text</h3>
          <textarea rows="2" placeholder="Beschriftung (max. 2 Zeilen)" bind:value={doc.text}></textarea>
          <label>Schriftgröße <input type="range" min="8" max="20" bind:value={doc.textSize} /></label>
          <div class="seg">
            <button class:active={doc.align === "left"} onclick={() => (doc.align = "left")}>⬅ Links</button>
            <button class:active={doc.align === "center"} onclick={() => (doc.align = "center")}>⬌ Mitte</button>
            <button class:active={doc.align === "right"} onclick={() => (doc.align = "right")}>➡ Rechts</button>
          </div>
        </section>
      </div>
    </div>

    <footer>
      <button onclick={resetAuto}>↺ Zurück auf automatisch</button>
      <span class="spacer"></span>
      <button onclick={onclose}>Abbrechen</button>
      <button class="primary" onclick={save}>Speichern & aufs Board</button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed; inset: 0; z-index: 50; display: flex; align-items: center; justify-content: center;
    background: rgba(5, 6, 10, 0.75); backdrop-filter: blur(4px);
  }
  .dialog {
    width: min(1040px, 96vw); max-height: 94vh; display: flex; flex-direction: column; overflow: hidden;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius);
  }
  header, footer { display: flex; align-items: center; gap: 10px; padding: 14px 18px; border-bottom: 1px solid var(--border); }
  footer { border-top: 1px solid var(--border); border-bottom: none; }
  header h2 { margin: 0; font-size: 16px; flex: 1; }
  .spacer { flex: 1; }
  .body { display: grid; grid-template-columns: auto 1fr; gap: 18px; padding: 18px; overflow-y: auto; }
  .left { display: flex; flex-direction: column; gap: 10px; }
  canvas { width: 576px; height: 320px; cursor: crosshair; border-radius: 6px; box-shadow: 0 0 0 1px #000, 0 0 24px rgba(124, 92, 255, 0.3); touch-action: none; }
  .actual { width: 72px; height: 40px; image-rendering: pixelated; border: 1px solid var(--border); }
  .tools, .seg { display: flex; flex-wrap: wrap; gap: 6px; }
  .right { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  section { display: flex; flex-direction: column; gap: 8px; }
  label { display: flex; flex-direction: column; gap: 3px; font-size: 12px; color: var(--text-dim); }
  .row { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--text-dim); }
  .row input { width: 80px; }
  textarea {
    font: inherit; color: var(--text); background: var(--bg); border: 1px solid var(--border);
    border-radius: var(--radius-sm); padding: 6px 8px; resize: none; user-select: text;
  }
  .btn { flex-direction: row; display: inline-flex; align-items: center; padding: 6px 12px; border: 1px solid var(--border);
    border-radius: var(--radius-sm); background: var(--surface-2); cursor: pointer; color: var(--text); font-size: 14px; }
  .hint { margin: 0; }
</style>
