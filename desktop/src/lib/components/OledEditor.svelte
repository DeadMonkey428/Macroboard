<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { appState, keyLayout, lastError } from "$lib/store";
  import { keyFace } from "$lib/labels";
  import { iconFor } from "$lib/icons";
  import { H, W, toBase64 } from "$lib/oled";
  import { PIXELS, autoDoc, decodePaint, encodePaint, hitElement, normalizeDoc, type OledDoc, type Rect } from "$lib/oledDoc";
  import { finish, renderLayout } from "$lib/oledRender";
  import IconPicker from "./IconPicker.svelte";

  let { index, onclose }: { index: number; onclose: () => void } = $props();
  const ZOOM = 8;

  const entry = $derived($appState?.config?.keys[index] ?? { type: "none" as const });
  const action = $derived($appState?.actions.keys[String(index)]);
  let appIcon: string | null = $state(null);
  // Editor wird je Taste neu geöffnet: Anfangswerte festhalten ist gewollt
  // svelte-ignore state_referenced_locally
  const appIconLoaded = iconFor(action?.kind === "open" ? action.target : null);
  // svelte-ignore state_referenced_locally
  const custom = $appState?.oled_custom?.[index];

  /** Startdokument: eigenes Design, sonst das automatische Bild der Taste. */
  function initialDoc(): OledDoc {
    if (custom) return normalizeDoc(custom.doc as Partial<OledDoc>);
    const face = keyFace(entry, action, $keyLayout);
    return autoDoc(index, entry.type, face.icon, face.text, entry.type === "host" && action?.kind === "open" && !!action.target);
  }

  let doc: OledDoc = $state(initialDoc());
  let base: Uint8Array = $state(new Uint8Array(PIXELS)); // Icon + Text, ohne Pixel-Änderungen
  let paint: Uint8Array = $state(decodePaint(doc.paint));
  let tool: "move" | "pen" | "eraser" = $state("move");
  let picking = $state(false);
  let canvas: HTMLCanvasElement;
  let textRect: Rect | null = $state(null);
  let selected: "icon" | "text" | null = $state(null);
  let hover: "icon" | "text" | null = $state(null);

  onMount(() => {
    appIconLoaded.then((u) => {
      appIcon = u;
      // automatisches Bild ohne Programm-Icon (URL, leer): Emoji statt Lücke – wie auf dem Board
      if (!custom && !u && doc.icon?.kind === "app") {
        const e = keyFace(entry, action, $keyLayout).icon;
        doc.icon = e ? { kind: "emoji", char: e } : null;
      }
    });
  });

  // Basisbild neu zeichnen, wenn sich Icon/Text/Position ändern (nicht bei Pixel-Änderungen).
  // Nur das Ergebnis des neuesten Durchlaufs zählt (Bilder laden unterschiedlich schnell).
  const layout = $derived(JSON.stringify({ ...doc, paint: "", invert: false }) + appIcon);
  let renderSeq = 0;
  $effect(() => {
    layout;
    const n = ++renderSeq;
    renderLayout($state.snapshot(doc) as OledDoc, appIcon).then((r) => {
      if (n !== renderSeq) return;
      base = r.bits;
      textRect = r.textRect;
    });
  });

  const result = $derived(finish(base, { ...doc, paint: encodePaint(paint) }));

  const iconRect = $derived(doc.icon ? { x: doc.iconX, y: doc.iconY, w: doc.iconSize, h: doc.iconSize } : null);

  // Vergrößerte Ansicht mit Pixelraster + Rahmen um angefasstes/überfahrenes Element
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const { bits } = result;
    ctx.fillStyle = "#05070b";
    ctx.fillRect(0, 0, W * ZOOM, H * ZOOM);
    ctx.fillStyle = "#bfe3ff";
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (bits[y * W + x]) ctx.fillRect(x * ZOOM, y * ZOOM, ZOOM - 1, ZOOM - 1);
    if (tool !== "move") return;
    for (const [el, r] of [["icon", iconRect], ["text", textRect]] as const) {
      if (!r || (el !== selected && el !== hover)) continue;
      ctx.setLineDash(el === selected ? [6, 4] : [2, 4]);
      ctx.strokeStyle = el === selected ? "#ff2e88" : "#7c5cff";
      ctx.lineWidth = 2;
      ctx.strokeRect(r.x * ZOOM - 2, r.y * ZOOM - 2, r.w * ZOOM + 4, r.h * ZOOM + 4);
      ctx.setLineDash([]);
    }
  });

  /** Mausposition in OLED-Pixeln */
  function at(e: PointerEvent | WheelEvent): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * W, ((e.clientY - r.top) / r.height) * H];
  }

  // --- Verschieben (Ziehen), Größe (Mausrad), Pfeiltasten ---
  // mindestens 4 px bleiben sichtbar – sonst ließe sich ein Element nicht mehr anfassen
  const keep = (v: number, size: number, max: number) => Math.round(Math.min(max - 4, Math.max(4 - size, v)));
  function moveBy(el: "icon" | "text", dx: number, dy: number) {
    if (el === "icon") {
      doc.iconX = keep(doc.iconX + dx, doc.iconSize, W);
      doc.iconY = keep(doc.iconY + dy, doc.iconSize, H);
    } else if (textRect) {
      // erster Zug am Text: von der automatischen auf eine freie Position wechseln
      doc.textX = keep((doc.textX ?? textRect.x) + dx, textRect.w, W);
      doc.textY = keep((doc.textY ?? textRect.y) + dy, textRect.h, H);
    }
  }
  function resizeBy(el: "icon" | "text", d: number) {
    if (el === "icon") doc.iconSize = Math.min(40, Math.max(8, doc.iconSize + d));
    else doc.textSize = Math.min(24, Math.max(8, doc.textSize + (doc.font === "pixel" ? 8 * Math.sign(d) : d)));
  }

  // --- Pixel-Werkzeuge ---
  function paintAt(e: PointerEvent) {
    const [fx, fy] = at(e);
    const x = Math.floor(fx);
    const y = Math.floor(fy);
    if (x < 0 || y < 0 || x >= W || y >= H) return;
    // Stift wirkt auf das Sichtbare: bei invertiertem Bild intern umgekehrt
    const value = (tool === "pen") !== doc.invert ? 1 : 2;
    if (paint[y * W + x] !== value) {
      const next = paint.slice();
      next[y * W + x] = value;
      paint = next;
    }
  }

  let drag: { el: "icon" | "text"; x: number; y: number } | null = null;
  let drawing = false;
  function down(e: PointerEvent) {
    canvas.setPointerCapture(e.pointerId);
    if (tool !== "move") {
      drawing = true;
      paintAt(e);
      return;
    }
    const [x, y] = at(e);
    selected = hitElement(doc, textRect, x, y);
    if (selected) drag = { el: selected, x, y };
  }
  function move(e: PointerEvent) {
    if (drawing) return paintAt(e);
    const [x, y] = at(e);
    if (drag) {
      const dx = Math.round(x - drag.x);
      const dy = Math.round(y - drag.y);
      if (dx || dy) {
        moveBy(drag.el, dx, dy);
        drag = { ...drag, x: drag.x + dx, y: drag.y + dy };
      }
    } else if (tool === "move") {
      hover = hitElement(doc, textRect, x, y);
    }
  }
  function up() {
    drawing = false;
    drag = null;
  }
  function wheel(e: WheelEvent) {
    if (tool !== "move") return;
    const [x, y] = at(e);
    const el = hitElement(doc, textRect, x, y) ?? selected;
    if (!el) return;
    e.preventDefault();
    selected = el;
    resizeBy(el, e.deltaY < 0 ? 1 : -1);
  }
  function keydown(e: KeyboardEvent) {
    if (!selected || tool !== "move" || (e.target as HTMLElement).closest("input, textarea")) return;
    const step = e.shiftKey ? 5 : 1;
    const d = ({ ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] } as Record<string, number[]>)[e.key];
    if (!d) return;
    e.preventDefault();
    moveBy(selected, d[0], d[1]);
  }

  // --- Bild importieren ---
  function importImage(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    // auf höchstens 80×80 verkleinern: das Original (evtl. MB groß) landet sonst in oled_icons.json
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const k = Math.min(1, 80 / Math.max(img.naturalWidth, img.naturalHeight));
      const c = Object.assign(document.createElement("canvas"), {
        width: Math.max(1, Math.round(img.naturalWidth * k)),
        height: Math.max(1, Math.round(img.naturalHeight * k)),
      });
      c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
      URL.revokeObjectURL(url);
      doc.icon = { kind: "image", dataUrl: c.toDataURL("image/png") };
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      lastError.set("Bild konnte nicht gelesen werden.");
    };
    img.src = url;
  }

  async function save() {
    try {
      // frisch rendern (mit geladenem Programm-Icon) statt ein evtl. veraltetes Zwischenbild zu senden
      const finalDoc = { ...($state.snapshot(doc) as OledDoc), paint: encodePaint(paint) };
      const r = await renderLayout(finalDoc, await appIconLoaded);
      await invoke("set_oled_custom", { key: index, doc: finalDoc, data: toBase64(finish(r.bits, finalDoc).pages) });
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

<svelte:window onkeydown={keydown} />

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog">
    <header>
      <h2>OLED – Taste {index + 1}</h2>
      <button onclick={onclose}>✕</button>
    </header>

    <div class="body">
      <div class="left">
        <canvas bind:this={canvas} width={W * ZOOM} height={H * ZOOM} class:movetool={tool === "move"}
          class:grab={tool === "move" && hover} onpointerdown={down} onpointermove={move} onpointerup={up}
          onpointercancel={up} onpointerleave={() => (hover = null)} onwheel={wheel}></canvas>
        <div class="tools">
          <button class:active={tool === "move"} onclick={() => (tool = "move")}>✋ Verschieben</button>
          <button class:active={tool === "pen"} onclick={() => (tool = "pen")}>✏️ Stift</button>
          <button class:active={tool === "eraser"} onclick={() => (tool = "eraser")}>🧽 Radierer</button>
          <button class:active={doc.invert} onclick={() => (doc.invert = !doc.invert)}>◐ Invertieren</button>
          <button onclick={() => (paint = new Uint8Array(PIXELS))}>Pixel-Änderungen löschen</button>
        </div>
        <p class="hint">
          {tool === "move" ? "Icon oder Text ziehen · Mausrad = Größe · Pfeiltasten = 1 px (mit Shift 5 px)" : "Klicken und ziehen zum Malen"}
        </p>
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
        </section>

        <section>
          <h3>Text</h3>
          <textarea rows="2" placeholder="Beschriftung (max. 2 Zeilen)" bind:value={doc.text}></textarea>
          <div class="seg">
            {#each [["pixel", "▦ Pixel"], ["sans", "Sans"], ["mono", "Mono"], ["bold", "Fett"]] as [f, name]}
              <button class:active={doc.font === f}
                onclick={() => { doc.font = f as OledDoc["font"]; if (f === "pixel") doc.textSize = Math.max(8, Math.round(doc.textSize / 8) * 8); }}>{name}</button>
            {/each}
          </div>
          <label>
            Schriftgröße {doc.font === "pixel" ? `(${Math.round(doc.textSize / 8)}×)` : `(${doc.textSize} px)`}
            <input type="range" min="8" max="24" step={doc.font === "pixel" ? 8 : 1} bind:value={doc.textSize} />
          </label>
          {#if doc.font !== "pixel" && doc.textSize < 12}<p class="hint">Unter 12 px ist „Pixel“ meist besser lesbar.</p>{/if}
          <div class="seg">
            <button class:active={doc.align === "left" && doc.textX == null} onclick={() => { doc.align = "left"; doc.textX = null; doc.textY = null; }}>⬅ Links</button>
            <button class:active={doc.align === "center" && doc.textX == null} onclick={() => { doc.align = "center"; doc.textX = null; doc.textY = null; }}>⬌ Mitte</button>
            <button class:active={doc.align === "right" && doc.textX == null} onclick={() => { doc.align = "right"; doc.textX = null; doc.textY = null; }}>➡ Rechts</button>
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
  .body { display: grid; grid-template-columns: minmax(0, auto) minmax(260px, 1fr); gap: 18px; padding: 18px; overflow-y: auto; }
  .left { display: flex; flex-direction: column; gap: 10px; }
  canvas.movetool { cursor: default; }
  canvas.grab { cursor: grab; }
  canvas { width: min(576px, 52vw); aspect-ratio: 72 / 40; height: auto; cursor: crosshair; border-radius: 6px; box-shadow: 0 0 0 1px #000, 0 0 24px rgba(124, 92, 255, 0.3); touch-action: none; }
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
