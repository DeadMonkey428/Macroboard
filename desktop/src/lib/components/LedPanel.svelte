<script lang="ts">
  // Reiter „Licht“: Effekt fürs ganze Board · Farbe der gewählten Taste · Effekt beim Drücken.
  import { appState, lastError, updateConfig } from "$lib/store";
  import { invoke } from "@tauri-apps/api/core";
  import { FX, fxValue, migrateLeds, type Leds, type PressEffect, type RGB } from "$lib/leds";

  let { index, onselect }: { index: number; onselect: (i: number) => void } = $props();
  let sensitivityDraft = $state<number | null>(null);
  const sensitivity = $derived(sensitivityDraft ?? $appState?.prefs?.music_sensitivity ?? 55);
  function saveSensitivity() {
    if (sensitivityDraft === null) return;
    const value = sensitivityDraft;
    invoke("set_music_sensitivity", { sensitivity: value }).then(
      () => (sensitivityDraft = null),
      (err) => { sensitivityDraft = null; lastError.set(String(err)); },
    );
  }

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
    ["custom", "Eigenes Muster", false, false],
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
  const effectName = $derived(leds?.effect === "custom" ? (leds.pattern_name?.trim() || "Eigenes Muster") : effect?.[1] ?? "");
  const press = $derived(PRESS.find((p) => p[0] === leds?.press_effect));
  const tooOld = $derived(($appState?.proto ?? 6) < 6);
  const setLeds = (change: Partial<Leds>) => updateConfig((c) => (c.leds = { ...migrateLeds(c.leds), ...change }));
  const hex = (c: RGB | number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB;
  const setColor = (h: string) => updateConfig((c) => (c.leds.colors[index] = rgb(h)));
  const pct = (v: number, max: number) => Math.round((v / max) * 100);
  const musicLevel = $derived.by(() => {
    const bands = $appState?.audio?.music_bands;
    if (!bands) return 0;
    const level = $appState?.prefs?.music_source === "kick" ? bands[0]
      : $appState?.prefs?.music_source === "bass" ? bands[1]
      : $appState?.prefs?.music_source === "kick_bass" ? Math.max(bands[0], bands[1]) : bands[2];
    const amount = (sensitivity - 10) / 90;
    const threshold = 0.001 + (1 - amount) ** 2 * 0.014;
    return Math.max(0, Math.min(1, (level - threshold) / Math.max(0.005, 0.04 - threshold)));
  });
  const mixerSection = $derived(({
    0: "Ruhig", 1: "Beat", 2: "Aufbau", 3: "Drop",
  } as Record<number, string>)[$appState?.audio?.music_section ?? 0]);
  const musicMixerEffect = $derived($appState?.music_mixer_effect ?? "breathe");
  const shownEffect = $derived($appState?.prefs?.music_leds && $appState.prefs.music_mixer ? musicMixerEffect : leds?.effect);
  const previewStyleNow = $derived(shownEffect);
  const shownName = $derived(shownEffect === leds?.effect ? effectName : EFFECTS.find((e) => e[0] === shownEffect)?.[1] ?? "");
  const musicLedColor = (i: number) => {
    const color = $appState?.status_leds?.[i] ?? leds?.colors[i];
    return color ? `rgb(${color[0]} ${color[1]} ${color[2]})` : "var(--panel)";
  };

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
          <button class:is-on={$appState.prefs.music_source === "kick"} aria-pressed={$appState.prefs.music_source === "kick"}
            onclick={() => invoke("set_music_source", { source: "kick" }).catch((err) => lastError.set(String(err)))}>Kick</button>
          <button class:is-on={$appState.prefs.music_source === "bass"} aria-pressed={$appState.prefs.music_source === "bass"}
            onclick={() => invoke("set_music_source", { source: "bass" }).catch((err) => lastError.set(String(err)))}>Bass</button>
          <button class:is-on={$appState.prefs.music_source === "kick_bass"} aria-pressed={$appState.prefs.music_source === "kick_bass"}
            onclick={() => invoke("set_music_source", { source: "kick_bass" }).catch((err) => lastError.set(String(err)))}>Kick+Bass</button>
          <button class:is-on={$appState.prefs.music_source === "melody"} aria-pressed={$appState.prefs.music_source === "melody"}
            onclick={() => invoke("set_music_source", { source: "melody" }).catch((err) => lastError.set(String(err)))}>Melodie</button>
        </div>
        <label class="check">
          <input type="checkbox" checked={$appState.prefs.music_auto_colors}
            onchange={(e) => invoke("set_music_auto_colors", { on: e.currentTarget.checked }).catch((err) => lastError.set(String(err)))} />
          Farben automatisch
        </label>
        <label class="check">
          <input type="checkbox" checked={$appState.prefs.music_mixer}
            onchange={(e) => invoke("set_music_mixer", { on: e.currentTarget.checked }).catch((err) => lastError.set(String(err)))} />
          Mixer
        </label>
        <div class="music-sensitivity">
          <div class="music-row"><label for="music-sensitivity">Empfindlichkeit</label><output>{sensitivity} %</output></div>
          <input id="music-sensitivity" class="sensitivity-slider" type="range" min="10" max="100" step="1"
            value={sensitivity} oninput={(e) => (sensitivityDraft = Number(e.currentTarget.value))} onchange={saveSensitivity} />
          <div class="sensitivity-scale"><span>Nur laut</span><span>Reagiert schnell</span></div>
        </div>
        <div class="music-row">
          <label for="music-flash-color">Beat-Farbe</label>
          <input id="music-flash-color" type="color" value={hex($appState.prefs.music_flash_color)}
            onchange={(e) => invoke("set_music_flash_color", { color: rgb(e.currentTarget.value) }).catch((err) => lastError.set(String(err)))} />
        </div>
        <div class="music-row">
          <label for="music-rest-color">Kickroll-Zwischenfarbe</label>
          <input id="music-rest-color" type="color" value={hex($appState.prefs.music_rest_color)}
            onchange={(e) => invoke("set_music_rest_color", { color: rgb(e.currentTarget.value) }).catch((err) => lastError.set(String(err)))} />
        </div>
        <div class="music-preview" aria-label="Live-Vorschau der Musikreaktion">
          <div class="music-preview-label">Live-Vorschau · {EFFECTS.find((e) => e[0] === previewStyleNow)?.[1] ?? ""}{$appState.prefs.music_mixer ? ` · ${mixerSection}` : ""}</div>
          <div class="music-preview-board">
            {#each Array.from({ length: 9 }, (_, i) => i) as i}
              <span style="background: {musicLedColor(i)}"></span>
            {/each}
          </div>
          <div class="music-meter"><span style="width: {Math.round(musicLevel * 100)}%"></span></div>
        </div>
      {/if}
    </div>
    <div class="sec">
      <div class="sec-h">Effekt · ganzes Board{shownName ? ` · ${shownName}` : ""}</div>
      <div class="grid-3">
        {#each EFFECTS as [k, name]}
          <button class="tile tile-row" class:is-on={shownEffect === k} aria-pressed={shownEffect === k} disabled={(tooOld && k === "dim") || (k === "custom" && ($appState?.proto ?? 0) < 11)}
            onclick={() => (tooOld ? updateConfig((c) => (c.leds.effect = k)) : setLeds({ effect: k }))}>{k === "custom" ? (leds.pattern_name?.trim() || name) : name}</button>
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
  .music-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 12px; }
  .music-sensitivity { display: grid; gap: 5px; }
  .music-sensitivity output { color: var(--accent); font-variant-numeric: tabular-nums; font-weight: 700; }
  .sensitivity-slider { width: 100%; accent-color: var(--accent); }
  .sensitivity-scale { display: flex; justify-content: space-between; color: var(--text-dim); font-size: 10px; }
  .music-row input[type="color"] { width: 44px; height: 28px; padding: 2px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); }
  .music-preview { display: grid; grid-template-columns: 1fr 74px; align-items: center; gap: 8px 12px; }
  .music-preview-label { font-size: 12px; color: var(--text-dim); }
  .music-preview-board { grid-column: 2; grid-row: 1 / span 2; display: grid; grid-template-columns: repeat(3, 18px); gap: 4px; padding: 7px; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .music-preview-board span { width: 18px; height: 18px; border-radius: 5px; box-shadow: inset 0 0 0 1px rgba(255,255,255,.08); }
  .music-meter { height: 5px; background: var(--panel); border-radius: 4px; overflow: hidden; }
  .music-meter span { display: block; height: 100%; background: var(--accent); transition: width 70ms linear; }
</style>
