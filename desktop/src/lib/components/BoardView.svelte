<script lang="ts">
  // Das Gerät: Ebene/Geste umschalten (gilt für alle 9 Tasten), Tastenkappen mit LED-Glühen und OLED.
  import { onMount } from "svelte";
  import { appState, current, keyLayout, oledLive, pressedKeys, releasedAt, view } from "$lib/store";
  import { boardTime, frame, type RGB } from "$lib/leds";
  import { keyFace, keyGlyph } from "$lib/labels";
  import { entryAt, type Gesture } from "$lib/keymap";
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
        colors = frame(s.config.leds, t, $pressedKeys, since).map((c, i) => s.status_leds?.[i] ?? c);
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
      {@const face = keyFace(entry, action, $keyLayout)}
      {@const full = ($current.layer ? $current.map.layer : $current.map.keys)?.[i]}
      {@const c = colors[i]}
      {@const showOled = displays.has(i) && plainView}
      {@const glow = `background: rgb(${c[0]} ${c[1]} ${c[2]}); opacity: ${Math.max(brightness * 1.2, 0.12)}`}
      <button
        bind:this={keyEls[i]}
        class="key"
        class:is-sel={selected === i}
        class:is-pressed={$pressedKeys[i]}
        class:is-drop={dropKey === i}
        class:is-empty={entry.type === "none"}
        class:has-oled={showOled}
        aria-label="Taste {i + 1}: {face.text}"
        aria-pressed={selected === i}
        onclick={() => { selected = i; tap(i); }}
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
  <span><Icon name="upload" />Programm, Datei, Ordner oder Sound aus dem Explorer auf eine Taste ziehen</span>
</div>

<style>
  .oled canvas { display: block; width: 100%; height: 100%; image-rendering: pixelated; }
  .key.is-pressed .oled { filter: invert(1); }
  .key-ico img { width: 28px; height: 28px; display: block; }
</style>
