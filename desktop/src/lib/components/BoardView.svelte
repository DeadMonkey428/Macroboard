<script lang="ts">
  import { onMount } from "svelte";
  import { appState, current, keyLayout, oledLive, pressedKeys, releasedAt } from "$lib/store";
  import { boardTime, frame, type RGB } from "$lib/leds";
  import { keyFace } from "$lib/labels";
  import { iconFor } from "$lib/icons";
  import { oledPreview } from "$lib/oledSync";
  import { H, W } from "$lib/oled";

  let {
    selected = $bindable(0),
    dropKey = null,
    keyEls = $bindable([]),
  }: { selected?: number; dropKey?: number | null; keyEls?: HTMLElement[] } = $props();

  let colors: RGB[] = $state(Array(9).fill([0, 0, 0]));
  let icons: Record<number, string | null> = $state({});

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
  const targets = $derived(JSON.stringify(Array.from({ length: 9 }, (_, i) => $current.action(i)?.target ?? "")));
  // OLED-Vorschau zeigt, was die Displays zeigen: die Standard-Belegung beim Tippen
  const plainView = $derived(!$current.profile && $current.layer === 0 && $current.gesture === "tap");
  $effect(() => {
    const list: string[] = JSON.parse(targets);
    list.forEach((t, i) => iconFor(t).then((url) => (icons = { ...icons, [i]: url })));
  });

  const brightness = $derived(($appState?.config?.leds.brightness ?? 77) / 255);
  const displays = $derived(new Set($appState?.displays ?? []));

  /** OLED-Bild (Seitenformat) in ein Canvas zeichnen – Vorschau, wie es auf der Taste aussieht. */
  function oled(canvas: HTMLCanvasElement, bytes: Uint8Array | undefined) {
    const draw = (b: Uint8Array | undefined) => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const img = ctx.createImageData(W, H);
      for (let y = 0; y < H; y++)
        for (let x = 0; x < W; x++) {
          const on = b ? (b[(y >> 3) * W + x] >> (y & 7)) & 1 : 0;
          const o = (y * W + x) * 4;
          img.data.set(on ? [190, 225, 255, 255] : [6, 8, 12, 255], o);
        }
      ctx.putImageData(img, 0, 0);
    };
    draw(bytes);
    return { update: draw };
  }
</script>

<div class="board">
  {#each Array(9) as _, i}
    {@const entry = $current.entry(i)}
    {@const face = keyFace(entry, $current.action(i), $keyLayout)}
    {@const full = ($current.layer ? $current.map.layer : $current.map.keys)?.[i]}
    {@const c = colors[i]}
    <button
      bind:this={keyEls[i]}
      class="key"
      class:sel={selected === i}
      class:down={$pressedKeys[i]}
      class:drop={dropKey === i}
      style="--glow: rgb({c[0]} {c[1]} {c[2]}); --glow-alpha: {Math.max(brightness, 0.08)}"
      onclick={() => { selected = i; tap(i); }}
    >
      <span class="num">{i + 1}</span>
      {#if $current.gesture === "tap" && (full?.hold || full?.double)}
        <span class="gest" title="Auch beim Halten / Doppeltippen belegt">{full?.hold ? "⏱" : ""}{full?.double ? "2×" : ""}</span>
      {/if}
      {#if displays.has(i) && plainView}
        <canvas class="oled" width={W} height={H} use:oled={$oledLive[i] ?? $oledPreview[i]} title="OLED-Vorschau"></canvas>
      {:else if entry.type === "host" && icons[i]}
        <img class="appicon" src={icons[i]} alt="" />
      {:else}
        <span class="icon">{face.icon}</span>
      {/if}
      <span class="text">{face.text}</span>
    </button>
  {/each}
</div>

<style>
  .board {
    display: grid;
    grid-template-columns: repeat(3, var(--key-size));
    gap: calc(var(--gap) * 1.25);
    padding: calc(var(--gap) * 1.5);
    border-radius: calc(var(--radius) * 1.5);
    background: radial-gradient(circle at 50% 0%, #1a1e29, var(--bg) 70%);
    border: 1px solid var(--border);
    isolation: isolate;
  }
  .key {
    position: relative;
    width: var(--key-size);
    aspect-ratio: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 10px;
    background: linear-gradient(180deg, #1d212b, var(--surface));
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05), 0 6px 0 #0a0b0f;
    transition: transform 0.08s, box-shadow 0.08s, border-color 0.15s;
  }
  /* RGB-Leuchten unter der Taste */
  .key::after {
    content: "";
    position: absolute;
    inset: -4px;
    border-radius: calc(var(--radius) + 4px);
    background: var(--glow);
    opacity: var(--glow-alpha);
    filter: blur(var(--glow-blur));
    z-index: -1;
  }
  .key:hover { border-color: #3a4152; }
  .key.sel { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent), 0 6px 0 #0a0b0f; }
  .key.drop { border-color: var(--accent-2); box-shadow: 0 0 0 3px var(--accent-2), 0 0 24px var(--accent-2); }
  .key.down { transform: translateY(4px); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05), 0 2px 0 #0a0b0f; }
  .key.down::after { opacity: 1; filter: blur(calc(var(--glow-blur) * 1.5)); }
  .key.down .oled { filter: invert(1); }
  .num { position: absolute; top: 6px; left: 9px; font-size: 11px; color: var(--text-dim); }
  .gest { position: absolute; top: 5px; right: 8px; font-size: 10px; color: var(--accent); }
  .icon { font-size: 26px; line-height: 1; min-height: 26px; }
  .appicon { width: 32px; height: 32px; }
  .oled {
    width: 90px;
    height: 50px;
    image-rendering: pixelated;
    border-radius: 3px;
    box-shadow: 0 0 0 1px #000, 0 0 10px rgba(124, 92, 255, 0.25);
  }
  .text {
    font-size: 12px;
    text-align: center;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
</style>
