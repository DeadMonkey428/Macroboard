<script lang="ts">
  // Reiter „Licht“: Effekt fürs ganze Board · Farbe der gewählten Taste · Effekt beim Drücken.
  import { appState, lastError, updateConfig } from "$lib/store";
  import { invoke } from "@tauri-apps/api/core";
  import { FX, fxValue, migrateLeds, type Leds, type PressEffect, type RGB } from "$lib/leds";

  let { index, onselect }: { index: number; onselect: (i: number) => void } = $props();

  // [Schlüssel, Name, nutzt Tempo, nutzt Tastenfarben]
  const EFFECTS = [
    ["rainbow", "Regenbogen", true, false],
    ["wave", "Welle", true, false],
    ["spectrum", "Farbwechsel", true, false],
    ["plasma", "Plasma", true, false],
    ["comet", "Komet", true, false],
    ["twinkle", "Funkeln", true, true],
    ["breathe", "Atmen", true, true],
    ["static", "Statisch", false, true],
    ["dim", "Gedimmt", false, true],
    ["off", "Aus", false, false],
  ] as const;
  // [Schlüssel, Name, nutzt Dauer]
  const PRESS: [PressEffect, string, boolean][] = [
    ["glow", "Leuchten", false], ["fade", "Nachglühen", true], ["ring", "Ring", true],
    ["cross", "Kreuz", true], ["flash", "Blitz", true], ["off", "Aus", false],
  ];
  const SWATCHES = ["#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#00c7be", "#0a84ff", "#5e5ce6", "#bf5af2", "#ff2d92", "#ffffff"];

  // Alte Firmware liefert kein press_effect → so lesen, wie Firmware 0.9 es umdeuten würde
  const leds = $derived($appState?.config?.leds ? migrateLeds($appState.config.leds) : undefined);
  const effect = $derived(EFFECTS.find((e) => e[0] === leds?.effect));
  const press = $derived(PRESS.find((p) => p[0] === leds?.press_effect));
  const tooOld = $derived(($appState?.proto ?? 6) < 6);
  const setLeds = (change: Partial<Leds>) => updateConfig((c) => (c.leds = { ...migrateLeds(c.leds), ...change }));
  const hex = (c: RGB | number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB;
  const setColor = (h: string) => updateConfig((c) => (c.leds.colors[index] = rgb(h)));
  const pct = (v: number, max: number) => Math.round((v / max) * 100);

  // Einstellungen je Effekt (Firmware 0.12): Name, Anzeige des Werts
  const PARAM: Record<string, [string, (v: number) => string]> = {
    width: ["Breite", (v) => String(v)],
    tail: ["Schweif", (v) => String(v)],
    density: ["Dichte", (v) => `${v * 10} %`],
    low: ["Untergrenze", (v) => `${v * 10} %`],
    level: ["Stärke", (v) => `${v * 2} %`],
  };
  const DIRS = ["Diagonal", "Waagrecht", "Senkrecht", "Von der Mitte"];
  const fxOk = $derived(($appState?.proto ?? 0) >= 9);
  const params = $derived(leds ? Object.entries(FX[leds.effect] ?? {}) : []);
  function setFx(name: string, v: number) {
    if (!leds) return;
    const e = leds.effect;
    setLeds({ fx: { ...leds.fx, [e]: { ...leds.fx?.[e], [name]: v } } });
  }
</script>

{#if leds}
  <div class="dock-cols">
    <div class="sec">
      <label class="check">
        <input type="checkbox" checked={$appState?.prefs?.music_leds ?? false} disabled={($appState?.proto ?? 0) < 7}
          onchange={(e) => invoke("set_music_leds", { on: e.currentTarget.checked }).catch((err) => lastError.set(String(err)))} />
        Auf Musik reagieren
      </label>
      {#if $appState?.prefs?.music_leds}
        <div class="seg seg-full" role="group" aria-label="Musikquelle">
          <button class:is-on={$appState.prefs.music_source === "bass"} aria-pressed={$appState.prefs.music_source === "bass"}
            onclick={() => invoke("set_music_source", { source: "bass" }).catch((err) => lastError.set(String(err)))}>Bass</button>
          <button class:is-on={$appState.prefs.music_source === "melody"} aria-pressed={$appState.prefs.music_source === "melody"}
            onclick={() => invoke("set_music_source", { source: "melody" }).catch((err) => lastError.set(String(err)))}>Melodie</button>
        </div>
      {/if}
    </div>
    <div class="sec">
      <div class="sec-h">Effekt · ganzes Board</div>
      <div class="grid-3">
        {#each EFFECTS as [k, name]}
          <button class="tile tile-row" class:is-on={leds.effect === k} aria-pressed={leds.effect === k} disabled={tooOld && k === "dim"}
            onclick={() => (tooOld ? updateConfig((c) => (c.leds.effect = k)) : setLeds({ effect: k }))}>{name}</button>
        {/each}
      </div>
      <div class="slider"><label for="br">Helligkeit</label>
        <input id="br" type="range" min="0" max="255" value={leds.brightness} oninput={(e) => updateConfig((c) => (c.leds.brightness = +e.currentTarget.value))} />
        <output>{pct(leds.brightness, 255)} %</output></div>
      <div class="slider"><label for="sp">Tempo</label>
        <input id="sp" type="range" min="1" max="10" value={leds.speed} disabled={!effect?.[2]} oninput={(e) => updateConfig((c) => (c.leds.speed = +e.currentTarget.value))} />
        <output>{leds.speed}</output></div>
      {#if params.length && fxOk}
        {#each params as [name, [lo, hi]]}
          {#if name === "dir"}
            <div class="seg seg-full" role="group" aria-label="Richtung">
              {#each DIRS as label, d}
                <button class:is-on={fxValue(leds, leds.effect, "dir") === d} aria-pressed={fxValue(leds, leds.effect, "dir") === d}
                  style="padding:0 6px" onclick={() => setFx("dir", d)}>{label}</button>
              {/each}
            </div>
          {:else}
            <div class="slider"><label for="fx-{name}">{PARAM[name]?.[0] ?? name}</label>
              <input id="fx-{name}" type="range" min={lo} max={hi} value={fxValue(leds, leds.effect, name)} oninput={(e) => setFx(name, +e.currentTarget.value)} />
              <output>{PARAM[name]?.[1](fxValue(leds, leds.effect, name)) ?? fxValue(leds, leds.effect, name)}</output></div>
          {/if}
        {/each}
      {:else if params.length}
        <p class="hint">Einstellungen je Effekt brauchen Firmware 0.12 – unter Optionen aktualisieren.</p>
      {/if}
      <p class="hint">Klick auf eine Taste der Vorschau zeigt den Effekt beim Drücken.</p>
    </div>

    <div class="sec" class:off={!effect?.[3]}>
      <div class="sec-h">Farbe · Taste {index + 1}</div>
      <div class="swatches">
        {#each SWATCHES as h}
          <button class="sw" class:is-on={hex(leds.colors[index]) === h} style="background: {h}" aria-label="Farbe {h}" onclick={() => setColor(h)}></button>
        {/each}
        <input type="color" aria-label="Eigene Farbe" value={hex(leds.colors[index])} oninput={(e) => setColor(e.currentTarget.value)} />
      </div>
      <div class="row" style="align-items:flex-start;gap:14px">
        <div class="minis">
          {#each leds.colors as col, i}
            <button class="mk" class:is-on={i === index} style="background: {hex(col)}" aria-label="Taste {i + 1} wählen" onclick={() => onselect(i)}>{i + 1}</button>
          {/each}
        </div>
        <div class="ctx-sub">Alle Tastenfarben. Antippen wählt die Taste.{effect?.[3] ? "" : " Der gewählte Effekt nutzt keine Tastenfarben."}</div>
      </div>
    </div>

    <!-- Firmware ≤ 0.8 kennt die Felder nicht und würde die umgedeutete Config falsch speichern -->
    <div class="sec" class:off={tooOld} inert={tooOld}>
      <div class="sec-h">Beim Drücken</div>
      <div class="grid-3">
        {#each PRESS as [k, name]}
          <button class="tile tile-row" class:is-on={leds.press_effect === k} aria-pressed={leds.press_effect === k} onclick={() => setLeds({ press_effect: k })}>{name}</button>
        {/each}
      </div>
      <div class="slider"><label for="du">Dauer</label>
        <input id="du" type="range" min="1" max="10" value={leds.press_dur ?? 4} disabled={!press?.[2]} oninput={(e) => setLeds({ press_dur: +e.currentTarget.value })} />
        <output>{leds.press_dur ?? 4}</output></div>
      <div class="row" class:off={leds.press_effect === "off"}>
        <label class="check"><input type="checkbox" checked={leds.press_color === null}
          onchange={(e) => setLeds({ press_color: e.currentTarget.checked ? null : [255, 255, 255] })} />Bunt statt eigener Farbe</label>
        <input type="color" aria-label="Farbe beim Drücken" disabled={leds.press_color === null} value={hex(leds.press_color ?? [255, 255, 255])}
          oninput={(e) => setLeds({ press_color: rgb(e.currentTarget.value) })} />
      </div>
      {#if tooOld}<p class="hint warn-text">Druck-Effekte brauchen Firmware 0.9 – unter Optionen aktualisieren.</p>{/if}
    </div>
  </div>
{/if}

<style>
  .off { opacity: 0.45; }
  .mk { color: #0b0b0b; text-shadow: 0 0 2px rgba(255, 255, 255, 0.6); }
</style>
