<script lang="ts">
  import { onMount } from "svelte";
  import { appState, keyLayout, pressedAt, pressedKeys } from "$lib/store";
  import { boardTime, frame, type RGB } from "$lib/leds";
  import { keyFace } from "$lib/labels";

  let { selected = $bindable(0) }: { selected?: number } = $props();

  let colors: RGB[] = $state(Array(9).fill([0, 0, 0]));

  // Effekt live nachrechnen – gleiche Formel und gleiche Uhr wie das Board
  onMount(() => {
    let raf = 0;
    const tick = () => {
      const s = $appState;
      if (s?.config) {
        const now = Date.now();
        const t = s.time_ms_at ? boardTime(now, s.time_ms_at) : performance.now() / 1000;
        const since = $pressedAt.map((p) => (p ? (now - p) / 1000 : 1000));
        colors = frame(s.config.leds, t, $pressedKeys, since);
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });

  const brightness = $derived(($appState?.config?.leds.brightness ?? 77) / 255);
</script>

<div class="board">
  {#each Array(9) as _, i}
    {@const entry = $appState?.config?.keys[i] ?? { type: "none" as const }}
    {@const face = keyFace(entry, $appState?.actions.keys[String(i)], $keyLayout)}
    {@const c = colors[i]}
    <button
      class="key"
      class:sel={selected === i}
      class:down={$pressedKeys[i]}
      style="--glow: rgb({c[0]} {c[1]} {c[2]}); --glow-alpha: {Math.max(brightness, 0.08)}"
      onclick={() => (selected = i)}
    >
      <span class="num">{i + 1}</span>
      <span class="icon">{face.icon}</span>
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
  .key.down { transform: translateY(4px); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05), 0 2px 0 #0a0b0f; }
  .key.down::after { opacity: 1; filter: blur(calc(var(--glow-blur) * 1.5)); }
  .num { position: absolute; top: 6px; left: 9px; font-size: 11px; color: var(--text-dim); }
  .icon { font-size: 26px; line-height: 1; min-height: 26px; }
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
