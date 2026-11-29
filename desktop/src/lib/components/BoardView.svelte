<script lang="ts">
  // Das Gerät: Ebene/Geste umschalten (gilt für alle 9 Tasten), Tastenkappen mit LED-Glühen und OLED.
  import { onMount } from "svelte";
  import { appState, clearKeyAt, copyKey, copyKeyTo, current, keyClip, keyLayout, oledEditor, oledLive, pasteKey, pressedKeys, releasedAt, swapKey, undo, view } from "$lib/store";
  import { boardTime, frame, type RGB } from "$lib/leds";
  import { keyFace, keyGlyph, toggleOn } from "$lib/labels";
  import { entryAt, slotId, type Gesture } from "$lib/keymap";
  import { iconFor } from "$lib/icons";
  import { oledPreview } from "$lib/oledSync";
  import { H, W } from "$lib/oled";
  import { theme } from "$lib/theme";
  import Icon from "./Icon.svelte";

  let {
    selected = $bindable(0),
    dropKey = null,
    keyEls = $bindable([]),
  }: { selected?: number; dropKey?: number | null; keyEls?: HTMLElement[] } = $props();

  let colors: RGB[] = $state(Array(9).fill([0, 0, 0]));
  let icons: Record<number, string | null> = $state({});
  const v8 = $derived(($appState?.proto ?? 0) >= 8);
  const GESTURES: [Gesture, string][] = [["tap", "Tippen"], ["hold", "Halten"], ["double", "Doppelt"]];

  // Klick in der Vorschau = kurzer Druck (nur Anzeige), damit man den Druck-Effekt sieht
  function tap(i: number) {
    const set = (on: boolean) => pressedKeys.update((p) => p.map((v, k) => (k === i ? on : v)));
    set(true);
    setTimeout(() => {
      set(false);
      releasedAt.update((p) => p.map((v, k) => (k === i ? Date.now() : v)));
    }, 150);
  }

  // --- Kontextmenü, Tauschen, Ziehen (Zeiger statt HTML-Drag: das fängt Tauri fürs Datei-Ablegen ab), Tastenkürzel ---
  let menu: { x: number; y: number; key: number } | null = $state(null);
  let swapFrom: number | null = $state(null);
  let drag: { from: number; x: number; y: number; on: boolean; over: number | null } | null = $state(null);
  let dragged = false;
  const keyUnder = (x: number, y: number) => {
    const i = keyEls.indexOf(document.elementFromPoint(x, y)?.closest(".key") as HTMLElement);
    return i >= 0 ? i : null;
  };
  function openMenu(e: MouseEvent, i: number) {
    e.preventDefault();
    selected = i;
    swapFrom = null;
    menu = { x: Math.min(e.clientX, innerWidth - 240), y: Math.min(e.clientY, innerHeight - 340), key: i };
  }
  function run(f: () => void) {
    f(); // zuerst: {@const k = menu.key} wird erst beim Lesen ausgewertet – nach menu = null wäre es weg
    menu = null;
  }
  function pick(i: number) {
    if (dragged) return;
    if (swapFrom !== null) {
      swapKey(swapFrom, i);
      swapFrom = null;
    } else tap(i);
    selected = i;
  }
  function down(e: PointerEvent, i: number) {
    if (e.button === 0) drag = { from: i, x: e.clientX, y: e.clientY, on: false, over: null };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) drag.on = true;
    if (drag.on) drag.over = keyUnder(e.clientX, e.clientY);
  }
  function up(e: PointerEvent) {
    if (drag?.on) {
      dragged = true; // der folgende Klick (zurück auf dieselbe Taste) wählt nicht aus
      setTimeout(() => (dragged = false));
      if (drag.over !== null && drag.over !== drag.from) {
        (e.altKey ? copyKeyTo : swapKey)(drag.from, drag.over);
        selected = drag.over;
      }
    }
    drag = null;
  }
  function keydown(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.closest?.("input, textarea, select, [contenteditable]") || $oledEditor !== null || $appState?.test_mode) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    const arrows: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -3, ArrowDown: 3 };
    if (e.key === "Escape") {
      menu = null;
      swapFrom = null;
    } else if (ctrl && k === "z") undo();
    else if (ctrl && k === "c") copyKey(selected);
    else if (ctrl && k === "v") pasteKey(selected);
    else if (e.key === "Delete") clearKeyAt(selected);
    else if (!ctrl && !e.altKey && /^[1-9]$/.test(e.key)) selected = Number(e.key) - 1;
    else if (!ctrl && e.key in arrows) {
      const n = selected + arrows[e.key];
      const sameRow = Math.abs(arrows[e.key]) !== 1 || Math.floor(n / 3) === Math.floor(selected / 3);
      if (n >= 0 && n < 9 && sameRow) selected = n;
    } else return;
    e.preventDefault();
  }
  function gestureOf(i: number, g: Gesture) {
    selected = i;
    view.update((v) => ({ ...v, gesture: g }));
  }

  // Effekt live nachrechnen – gleiche Formel und gleiche Uhr wie das Board
  onMount(() => {
    let raf = 0;
    const tick = () => {
      const s = $appState;
      if (s?.config) {
        const now = Date.now();
        const t = s.time_ms_at ? boardTime(now, s.time_ms_at) : performance.now() / 1000;
        const since = $releasedAt.map((p) => (p ? (now - p) / 1000 : 1000));
        // Status-Licht vom PC (z. B. Mikro stumm) liegt wie am Board über allen Effekten
        // Keep the same order as firmware: music/status colors are the base, press effects go on top.
        colors = frame(s.config.leds, t, $pressedKeys, since, s.status_leds);
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });

  // Echte Programm-Icons für Applikationen-Tasten
  const targets = $derived(JSON.stringify(Array.from({ length: 9 }, (_, i) => ($current.action(i)?.kind === "open" ? $current.action(i)?.target : "") ?? "")));
  // OLED-Vorschau zeigt, was die Displays zeigen: die Standard-Belegung beim Tippen
  const plainView = $derived(!$current.profile && $current.layer === 0 && $current.gesture === "tap");
  $effect(() => {
    const list: string[] = JSON.parse(targets);
    list.forEach((t, i) => iconFor(t).then((url) => (icons = { ...icons, [i]: url })));
  });

  const brightness = $derived(($appState?.config?.leds.brightness ?? 77) / 255);
  const displays = $derived(new Set($appState?.displays ?? []));
  const count = (g: Gesture) => Array.from({ length: 9 }, (_, i) => entryAt($current.map, i, $current.layer, g)).filter((e) => e.type !== "none").length;
  const layerKey = $derived(($current.map.keys ?? []).findIndex((e) => e?.type === "layer"));

  /** OLED-Bild (Seitenformat) in ein Canvas zeichnen – Vorschau, wie es auf der Taste aussieht. */
  function oled(canvas: HTMLCanvasElement, p: { bytes: Uint8Array | undefined; theme: string }) {
    const draw = ({ bytes: b }: typeof p) => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const css = getComputedStyle(canvas);
      const ink = (css.getPropertyValue("--oled-ink").trim().match(/[0-9a-f]{2}/gi) ?? ["f2", "f6", "ff"]).map((h) => parseInt(h, 16));
      const img = ctx.createImageData(W, H);
      for (let y = 0; y < H; y++)
        for (let x = 0; x < W; x++) {
          const on = b ? (b[(y >> 3) * W + x] >> (y & 7)) & 1 : 0;
          img.data.set(on ? [...ink, 255] : [0, 0, 0, 0], (y * W + x) * 4);
        }
      ctx.putImageData(img, 0, 0);
    };
    draw(p);
    return { update: draw };
  }
</script>

<svelte:window onkeydown={keydown} onpointermove={move} onpointerup={up} />

{#if v8}
  <div class="lens">
    <span class="lens-l">Ansicht</span>
    <div class="seg seg-accent" role="group" aria-label="Ebene anzeigen">
      <button class:is-on={$current.layer === 0} aria-pressed={$current.layer === 0} onclick={() => view.update((v) => ({ ...v, layer: 0 }))}>Ebene 1</button>
      <button class:is-on={$current.layer === 1} aria-pressed={$current.layer === 1} onclick={() => view.update((v) => ({ ...v, layer: 1 }))}
        title="Gilt, solange eine Taste mit „Ebene 2“ gehalten wird">Ebene 2</button>
    </div>
    <div class="seg" role="group" aria-label="Geste anzeigen">
      {#each GESTURES as [g, name]}
        <button class:is-on={$current.gesture === g} aria-pressed={$current.gesture === g} onclick={() => view.update((v) => ({ ...v, gesture: g }))}>
          {name} <span class="seg-count">{count(g)}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}

<div class="plate">
  <div class="plate-top">
    <span>MACROBOARD</span>
    {#if v8}
      <span class="leds" aria-label="Ebene {$current.layer + 1} angezeigt">
        <span class="lled" class:is-on={$current.layer === 0}><i></i>E1</span>
        <span class="lled" class:is-on={$current.layer === 1}><i></i>E2</span>
      </span>
    {/if}
  </div>
  <div class="plate-grid">
    {#each Array(9) as _, i}
      {@const entry = $current.entry(i)}
      {@const action = $current.action(i)}
      {@const tog = $appState ? toggleOn($appState, slotId(i, $current.layer, $current.gesture), action) : null}
      {@const face = tog === null ? keyFace(entry, action, $keyLayout) : { icon: "", text: action?.states?.[+tog]?.label ?? "" }}
      {@const full = ($current.layer ? $current.map.layer : $current.map.keys)?.[i]}
      {@const c = colors[i]}
      {@const showOled = displays.has(i) && plainView}
      {@const glow = `background: rgb(${c[0]} ${c[1]} ${c[2]}); opacity: ${Math.max(brightness * 1.2, 0.12)}`}
      <button
        bind:this={keyEls[i]}
        class="key"
        class:is-sel={selected === i}
        class:is-pressed={$pressedKeys[i]}
        class:is-drop={dropKey === i || (drag?.on && drag.over === i && drag.from !== i)}
        class:is-drag={drag?.on && drag.from === i}
        class:is-swap={swapFrom === i}
        class:is-empty={entry.type === "none"}
        class:has-oled={showOled}
        aria-label="Taste {i + 1}: {face.text}"
        aria-pressed={selected === i}
        onclick={() => pick(i)}
        onpointerdown={(e) => down(e, i)}
        oncontextmenu={(e) => openMenu(e, i)}
      >
        <span class="led" style={glow}></span>
        <span class="cap">
          <span class="key-num">{i + 1}</span>
          <span class="badges">
            {#if full?.hold}<span class="badge" class:is-on={$current.gesture === "hold"} title="Halten belegt">H</span>{/if}
            {#if full?.double}<span class="badge" class:is-on={$current.gesture === "double"} title="Doppelt belegt">2×</span>{/if}
          </span>
          {#if dropKey === i}
            <span class="key-ico"><Icon name="upload" /></span>
            <span class="key-label">Hier ablegen</span>
          {:else}
            {#if showOled}
              <span class="oled"><canvas width={W} height={H} use:oled={{ bytes: $oledLive[i] ?? $oledPreview[i], theme: $theme }}></canvas></span>
            {:else if entry.type === "host" && action?.kind === "open" && icons[i]}
              <span class="key-ico"><img src={icons[i]} alt="" /></span>
            {:else}
              <span class="key-ico"><Icon name={keyGlyph(entry, action)} /></span>
            {/if}
            <span class="key-label">{entry.type === "none" ? "Leer" : face.text}</span>
          {/if}
        </span>
        <span class="ledline" style={glow}></span>
      </button>
    {/each}
  </div>
</div>

<div class="legend">
  {#if v8}
    <span><span class="badge">H</span>Halten</span>
    <span><span class="badge">2×</span>Doppelt</span>
    {#if layerKey >= 0}<span><Icon name="layer" />Taste {layerKey + 1} halten = Ebene 2</span>{/if}
  {/if}
  <span><Icon name="swap" />Ziehen = tauschen · mit Alt = kopieren · Rechtsklick = Menü</span>
  <button class="tip" aria-label="Weitere Hinweise" data-tip="Programm, Datei, Ordner oder Sound aus dem Explorer auf eine Taste ziehen. Tastatur: 1–9 und Pfeile wählen, Strg+C/V kopieren/einfügen, Entf leert, Strg+Z macht rückgängig."><Icon name="info" /></button>
</div>
{#if swapFrom !== null}
  <div class="hint hint-acc"><Icon name="swap" /> Ziel-Taste für den Tausch mit Taste {swapFrom + 1} wählen · Esc bricht ab</div>
{/if}

{#if menu}
  {@const k = menu.key}
  {@const full = ($current.layer ? $current.map.layer : $current.map.keys)?.[k]}
  <div class="ctx-catch" role="presentation" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="ctx-menu" role="menu" style="left: {menu.x}px; top: {menu.y}px">
    <div class="lbl">Taste {k + 1}{v8 ? ` · Ebene ${$current.layer + 1}` : ""}</div>
    <button class="dd-item" role="menuitem" onclick={() => run(() => copyKey(k))}><Icon name="copy" />Kopieren<span class="kbd-hint">Strg C</span></button>
    <button class="dd-item" role="menuitem" disabled={!$keyClip} onclick={() => run(() => pasteKey(k))}><Icon name="paste" />Einfügen<span class="kbd-hint">Strg V</span></button>
    <button class="dd-item" role="menuitem" onclick={() => run(() => (swapFrom = k))}><Icon name="swap" />Tauschen mit …</button>
    {#if v8 && full?.type !== "layer"}
      <hr />
      {#each GESTURES as [g, name]}
        <button class="dd-item" class:is-on={$current.gesture === g} role="menuitem" onclick={() => run(() => gestureOf(k, g))}>
          <Icon name={g === "tap" ? "play" : g === "hold" ? "clock" : "copy"} />{name} {g === "tap" ? "bearbeiten" : (g === "hold" ? full?.hold : full?.double) ? "bearbeiten" : "belegen"}
        </button>
      {/each}
    {/if}
    {#if displays.has(k) && !$current.profile && !$appState?.oled_live?.[String(k)]}
      <button class="dd-item" role="menuitem" onclick={() => run(() => oledEditor.set(k))}><Icon name="image" />OLED bearbeiten</button>
    {/if}
    <hr />
    <button class="dd-item is-danger" role="menuitem" onclick={() => run(() => clearKeyAt(k))}><Icon name="trash" />Taste leeren<span class="kbd-hint">Entf</span></button>
  </div>
{/if}

<style>
  .oled canvas { display: block; width: 100%; height: 100%; image-rendering: pixelated; }
  .key.is-pressed .oled { filter: invert(1); }
  .key-ico img { width: 28px; height: 28px; display: block; }
</style>
