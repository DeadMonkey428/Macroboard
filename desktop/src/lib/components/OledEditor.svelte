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
  import Icon from "./Icon.svelte";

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
    const css = getComputedStyle(canvas);
    ctx.fillStyle = css.getPropertyValue("--oled-bg").trim() || "#030303";
    ctx.fillRect(0, 0, W * ZOOM, H * ZOOM);
    ctx.fillStyle = css.getPropertyValue("--oled-ink").trim() || "#f2f6ff";
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (bits[y * W + x]) ctx.fillRect(x * ZOOM, y * ZOOM, ZOOM - 1, ZOOM - 1);
    if (tool !== "move") return;
    for (const [el, r] of [["icon", iconRect], ["text", textRect]] as const) {
      if (!r || (el !== selected && el !== hover)) continue;
      ctx.setLineDash(el === selected ? [6, 4] : [2, 4]);
      ctx.strokeStyle = css.getPropertyValue("--accent").trim() || "#ff2e88";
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

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="oled-t">
    <div class="modal-h">
      <div><div id="oled-t" class="ctx-title">OLED · Taste {index + 1}</div><div class="ctx-sub">72 × 40 Pixel, einfarbig</div></div>
      <button class="btn btn-icon btn-ghost" aria-label="Schließen" onclick={onclose}><Icon name="x" /></button>
    </div>

    <div class="modal-b">
      <div class="canvas-wrap">
        <div class="seg" role="group" aria-label="Werkzeug" style="align-self:flex-start">
          <button class:is-on={tool === "move"} onclick={() => (tool = "move")}><Icon name="move" />Verschieben</button>
          <button class:is-on={tool === "pen"} onclick={() => (tool = "pen")}><Icon name="pen" />Stift</button>
          <button class:is-on={tool === "eraser"} onclick={() => (tool = "eraser")}><Icon name="eraser" />Radierer</button>
        </div>
        <div class="bezel">
          <canvas bind:this={canvas} width={W * ZOOM} height={H * ZOOM} class:movetool={tool === "move"}
            class:grab={tool === "move" && hover} onpointerdown={down} onpointermove={move} onpointerup={up}
            onpointercancel={up} onpointerleave={() => (hover = null)} onwheel={wheel}></canvas>
        </div>
        <p class="hint">
          {tool === "move" ? "Icon oder Text ziehen · Mausrad = Größe · Pfeiltasten = 1 px (mit Shift 5 px)" : "Klicken und ziehen zum Malen"}
        </p>
        <div class="row ctx-sub" style="gap:12px;flex-wrap:wrap">
          <span class="oled oled-1x"><img class="actual" alt="" src={(() => {
            const c = document.createElement("canvas"); c.width = W; c.height = H;
            const x = c.getContext("2d")!; const img = x.createImageData(W, H);
            result.bits.forEach((b, i) => img.data.set(b ? [242, 246, 255, 255] : [0, 0, 0, 0], i * 4));
            x.putImageData(img, 0, 0); return c.toDataURL();
          })()} /></span>
          Vorschau 1 : 1
          <span style="margin-left:auto" class="row">
            <button class="btn btn-sm" class:is-on={doc.invert} onclick={() => (doc.invert = !doc.invert)}><Icon name="invert" />Invertieren</button>
            <button class="btn btn-sm btn-ghost" onclick={() => (paint = new Uint8Array(PIXELS))}>Pixel-Änderungen löschen</button>
          </span>
        </div>
      </div>

      <div class="tools">
        <div class="sec">
          <div class="sec-h"><span class="row" style="gap:6px"><Icon name="book" />Icon</span></div>
          <div class="grid-2 icon-src">
            <button class="btn btn-sm" class:is-on={doc.icon?.kind === "lucide"} onclick={() => (picking = !picking)}>Bibliothek</button>
            <button class="btn btn-sm" class:is-on={doc.icon?.kind === "app"} disabled={!appIcon} onclick={() => (doc.icon = { kind: "app" })}>Programm</button>
            <label class="btn btn-sm">Bild…<input type="file" accept="image/*" onchange={importImage} hidden /></label>
            <button class="btn btn-sm" class:is-on={!doc.icon} onclick={() => (doc.icon = null)}>Kein</button>
          </div>
          {#if picking}
            <IconPicker selected={doc.icon?.kind === "lucide" ? doc.icon.name : ""}
              onpick={(name) => { doc.icon = { kind: "lucide", name }; picking = false; }} />
          {/if}
          <div class="row">
            <label class="ctx-sub" for="emoji">Emoji</label>
            <input id="emoji" class="input" maxlength="4" placeholder="🎧" value={doc.icon?.kind === "emoji" ? doc.icon.char : ""}
              oninput={(e) => (doc.icon = e.currentTarget.value ? { kind: "emoji", char: e.currentTarget.value } : null)} />
          </div>
          <div class="slider" style="grid-template-columns:50px minmax(0,1fr) 36px"><label for="isz">Größe</label>
            <input id="isz" type="range" min="8" max="40" bind:value={doc.iconSize} /><output>{doc.iconSize}</output></div>
        </div>

        <div class="sec">
          <div class="sec-h"><span class="row" style="gap:6px"><Icon name="text" />Text</span></div>
          <textarea class="input" rows="2" aria-label="Text für das Display" placeholder="Beschriftung (max. 2 Zeilen)" bind:value={doc.text}></textarea>
          <div class="seg seg-full" role="group" aria-label="Schrift">
            {#each [["pixel", "Pixel"], ["sans", "Sans"], ["mono", "Mono"], ["bold", "Fett"]] as [f, name]}
              <button class:is-on={doc.font === f}
                onclick={() => { doc.font = f as OledDoc["font"]; if (f === "pixel") doc.textSize = Math.max(8, Math.round(doc.textSize / 8) * 8); }}>{name}</button>
            {/each}
          </div>
          <div class="slider" style="grid-template-columns:50px minmax(0,1fr) 36px"><label for="tsz">Größe</label>
            <input id="tsz" type="range" min="8" max="24" step={doc.font === "pixel" ? 8 : 1} bind:value={doc.textSize} />
            <output>{doc.font === "pixel" ? `${Math.round(doc.textSize / 8)}×` : doc.textSize}</output></div>
          {#if doc.font !== "pixel" && doc.textSize < 12}<p class="hint">Unter 12 px ist „Pixel“ meist besser lesbar.</p>{/if}
          <div class="seg seg-full" role="group" aria-label="Ausrichtung">
            <button class:is-on={doc.align === "left" && doc.textX == null} onclick={() => { doc.align = "left"; doc.textX = null; doc.textY = null; }}>Links</button>
            <button class:is-on={doc.align === "center" && doc.textX == null} onclick={() => { doc.align = "center"; doc.textX = null; doc.textY = null; }}>Mitte</button>
            <button class:is-on={doc.align === "right" && doc.textX == null} onclick={() => { doc.align = "right"; doc.textX = null; doc.textY = null; }}>Rechts</button>
          </div>
        </div>
      </div>
    </div>

    <div class="modal-f">
      <button class="btn btn-ghost" style="margin-right:auto" onclick={resetAuto}><Icon name="undo" />Zurück auf automatisch</button>
      <button class="btn" onclick={onclose}>Abbrechen</button>
      <button class="btn btn-primary" onclick={save}>Speichern &amp; aufs Board</button>
    </div>
  </div>
</div>

<style>
  canvas { display: block; width: 100%; aspect-ratio: 72 / 40; height: auto; cursor: crosshair; border-radius: 4px; touch-action: none; }
  canvas.movetool { cursor: default; }
  canvas.grab { cursor: grab; }
  .actual { display: block; width: 72px; height: 40px; image-rendering: pixelated; }
  .icon-src { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .icon-src .btn { justify-content: center; }
</style>
