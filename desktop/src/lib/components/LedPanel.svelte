<script lang="ts">
  import { appState, updateConfig } from "$lib/store";
  import { migrateLeds, type Leds, type PressEffect, type RGB } from "$lib/leds";

  // [Schlüssel, Name, nutzt Tempo, nutzt Tastenfarben]
  const EFFECTS = [
    ["rainbow", "🌈 Regenbogen", true, false],
    ["wave", "🌊 Welle", true, false],
    ["spectrum", "🎨 Farbwechsel", true, false],
    ["plasma", "🫧 Plasma", true, false],
    ["comet", "☄ Komet", true, false],
    ["twinkle", "✨ Funkeln", true, true],
    ["breathe", "💨 Atmen", true, true],
    ["static", "▣ Statisch", false, true],
    ["dim", "🌙 Gedimmt", false, true],
    ["off", "○ Aus", false, false],
  ] as const;
  const current = $derived(EFFECTS.find((e) => e[0] === $appState?.config?.leds.effect));

  // [Schlüssel, Name, nutzt Dauer]
  const PRESS: [PressEffect, string, boolean][] = [
    ["glow", "✨ Leuchten", false], ["fade", "🔥 Nachglühen", true], ["ring", "💧 Ring", true],
    ["cross", "✚ Kreuz", true], ["flash", "⚡ Blitz", true], ["off", "○ Aus", false],
  ];
  // Alte Firmware liefert kein press_effect → so lesen, wie Firmware 0.9 es umdeuten würde
  const leds = $derived($appState?.config?.leds ? migrateLeds($appState.config.leds) : undefined);
  const press = $derived(PRESS.find((p) => p[0] === leds?.press_effect));
  const tooOld = $derived(($appState?.proto ?? 6) < 6);
  const setLeds = (change: Partial<Leds>) => updateConfig((c) => (c.leds = { ...migrateLeds(c.leds), ...change }));
  const hex = (c: RGB | number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB;

</script>

{#if leds}
  <section>
    <h3>Beleuchtung</h3>
    <div class="seg">
      {#each EFFECTS as [k, name]}
        <button class:active={leds.effect === k} disabled={tooOld && k === "dim"} onclick={() => (tooOld ? updateConfig((c) => (c.leds.effect = k)) : setLeds({ effect: k }))}>{name}</button>
      {/each}
    </div>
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
    <h4>Beim Drücken</h4>
    <!-- Firmware ≤ 0.8 kennt die Felder nicht und würde die umgedeutete Config falsch speichern -->
    <div class="press" class:off={tooOld} inert={tooOld}>
    <div class="seg">
      {#each PRESS as [k, name]}
        <button class:active={leds.press_effect === k} onclick={() => setLeds({ press_effect: k })}>{name}</button>
      {/each}
    </div>
    <div class="row" class:off={leds.press_effect === "off"}>
      <span>Farbe</span>
      <input type="color" disabled={leds.press_color === null} value={hex(leds.press_color ?? [255, 255, 255])}
        oninput={(e) => setLeds({ press_color: rgb(e.currentTarget.value) })} />
      <label class="check">
        <input type="checkbox" checked={leds.press_color === null}
          onchange={(e) => setLeds({ press_color: e.currentTarget.checked ? null : [255, 255, 255] })} />
        🌈 Bunt
      </label>
    </div>
    <label class:off={!press?.[2]}>Dauer
      <input type="range" min="1" max="10" value={leds.press_dur ?? 4}
        oninput={(e) => setLeds({ press_dur: +e.currentTarget.value })} />
    </label>
    </div>
    {#if tooOld}
      <p class="hint warn">Die Board-Firmware ist zu alt: Druck-Effekte brauchen Firmware 0.9 – unter ⚙ Einstellungen aktualisieren.</p>
    {/if}
    <p class="hint">Klick auf eine Taste der Vorschau zeigt den Effekt.</p>
  </section>
{/if}



<style>
  section { display: flex; flex-direction: column; gap: 10px; }
  .seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .seg button { padding: 6px 2px; font-size: 12px; white-space: nowrap; }
  label { display: flex; flex-direction: column; gap: 4px; color: var(--text-dim); font-size: 12px; }
  .colors { display: grid; grid-template-columns: repeat(9, 1fr); gap: 4px; }
  .row { display: grid; grid-template-columns: auto 1fr auto; gap: 8px; align-items: center; color: var(--text-dim); font-size: 12px; }
  .check { flex-direction: row; align-items: center; gap: 6px; }
  .off { opacity: 0.4; }
  h4 { margin: 4px 0 0; font-size: 13px; }
  .press { display: flex; flex-direction: column; gap: 10px; }
  .hint { margin: 0; }
  .warn { color: var(--warn); }
</style>
