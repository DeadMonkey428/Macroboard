<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { appState, updateConfig } from "$lib/store";
  import type { RGB } from "$lib/leds";

  // [Schlüssel, Name, nutzt Tempo, nutzt Tastenfarben]
  const EFFECTS = [
    ["rainbow", "🌈 Regenbogen", true, false],
    ["wave", "🌊 Welle", true, false],
    ["spectrum", "🎨 Farbwechsel", true, false],
    ["plasma", "🫧 Plasma", true, false],
    ["comet", "☄ Komet", true, false],
    ["twinkle", "✨ Funkeln", true, true],
    ["breathe", "💨 Atmen", true, true],
    ["reactive", "⚡ Nachglühen", true, true],
    ["ripple", "💧 Ripple", true, true],
    ["static", "▣ Statisch", false, true],
    ["off", "○ Aus", false, false],
  ] as const;
  const current = $derived(EFFECTS.find((e) => e[0] === $appState?.config?.leds.effect));

  const leds = $derived($appState?.config?.leds);
  const hex = (c: RGB | number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB;

  let autostart = $state(false);
  onMount(async () => (autostart = await invoke<boolean>("get_autostart")));
  async function toggleAutostart() {
    await invoke("set_autostart", { on: !autostart });
    autostart = await invoke<boolean>("get_autostart");
  }
</script>

{#if leds}
  <section>
    <h3>Beleuchtung</h3>
    <div class="seg">
      {#each EFFECTS as [k, name]}
        <button class:active={leds.effect === k} onclick={() => updateConfig((c) => (c.leds.effect = k))}>{name}</button>
      {/each}
    </div>
    {#if leds.effect === "reactive" || leds.effect === "ripple"}
      <p class="hint">Reagiert auf Tastendrücke – Farbe unten bei „Beim Drücken“.</p>
    {/if}
    <label>Helligkeit
      <input type="range" min="0" max="255" value={leds.brightness}
        oninput={(e) => updateConfig((c) => (c.leds.brightness = +e.currentTarget.value))} />
    </label>
    <label class:off={!current?.[2]}>Tempo
      <input type="range" min="1" max="10" value={leds.speed}
        oninput={(e) => updateConfig((c) => (c.leds.speed = +e.currentTarget.value))} />
    </label>
    <div class="colors" class:off={!current?.[3]}>
      {#each leds.colors as col, i}
        <input type="color" title="Taste {i + 1}" value={hex(col)}
          oninput={(e) => updateConfig((c) => (c.leds.colors[i] = rgb(e.currentTarget.value)))} />
      {/each}
    </div>
    <div class="row">
      <span>Beim Drücken</span>
      <input type="color" disabled={leds.press_color === null} value={hex(leds.press_color ?? [255, 255, 255])}
        oninput={(e) => updateConfig((c) => (c.leds.press_color = rgb(e.currentTarget.value)))} />
      <label class="check">
        <input type="checkbox" checked={leds.press_color === null}
          onchange={(e) => updateConfig((c) => (c.leds.press_color = e.currentTarget.checked ? null : [255, 255, 255]))} />
        keine
      </label>
    </div>
  </section>
{/if}

<section>
  <label class="check">
    <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
    Mit Windows starten (im Tray)
  </label>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 10px; }
  .seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .seg button { padding: 6px 2px; font-size: 12px; white-space: nowrap; }
  label { display: flex; flex-direction: column; gap: 4px; color: var(--text-dim); font-size: 12px; }
  .colors { display: grid; grid-template-columns: repeat(9, 1fr); gap: 4px; }
  .row { display: grid; grid-template-columns: auto 1fr auto; gap: 8px; align-items: center; color: var(--text-dim); font-size: 12px; }
  .check { flex-direction: row; align-items: center; gap: 6px; }
  .off { opacity: 0.4; }
</style>
