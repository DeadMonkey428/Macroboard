<script lang="ts">
  import { onMount } from "svelte";
  import { appState, updateConfig } from "$lib/store";
  import { hexColors, migrateLeds, PATTERN_STEPS, patternDuration, patternFrame, patternPosition, stepRgb, type Leds, type RGB } from "$lib/leds";
  import Icon from "./Icon.svelte";

  /** Im Editor: Farben als Liste; gespeichert wird kompakt (hexColors). */
  type PatternStep = { seconds: number; colors: RGB[] };
  let { onadd }: { onadd: () => void } = $props();
  type Template = { id: string; name: string; note: string; seconds: number; palette: RGB[]; mode: "wave" | "all" | "fire" };
  const TEMPLATES: Template[] = [
    { id: "wave", name: "Farbwelle", note: "Neonfarben wandern über die Tasten", seconds: 0.15, mode: "wave", palette: [[0, 220, 255], [10, 132, 255], [94, 92, 230], [191, 90, 242], [255, 45, 146], [255, 59, 48], [255, 149, 0], [255, 204, 0], [52, 199, 89]] },
    { id: "aurora", name: "Polarlicht", note: "Ruhige Türkis- und Violetttöne", seconds: 0.45, mode: "wave", palette: [[0, 199, 190], [48, 176, 199], [10, 132, 255], [94, 92, 230], [175, 82, 222], [94, 92, 230], [10, 132, 255], [48, 176, 199], [0, 199, 190]] },
    { id: "fire", name: "Feuer", note: "Warmes Flackern in Rot und Gold", seconds: 0.2, mode: "fire", palette: [[255, 45, 25], [255, 80, 0], [255, 145, 0], [255, 205, 45], [255, 65, 0], [220, 30, 10], [255, 110, 0], [255, 180, 20], [245, 45, 5]] },
    { id: "party", name: "Farbblitz", note: "Kräftige Farben wechseln im Takt", seconds: 0.3, mode: "all", palette: [[255, 45, 146], [0, 199, 190], [255, 204, 0], [94, 92, 230], [52, 199, 89]] },
  ];
  const hex = (c: RGB | number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB;
  const secondsLabel = (seconds: number) => seconds === 0 || seconds % 1 !== 0 ? seconds.toFixed(1) : seconds.toFixed(0);
  const leds = $derived($appState?.config?.leds ? migrateLeds($appState.config.leds) : undefined);
  const steps = $derived.by(() => {
    if (leds?.pattern?.length) return leds.pattern.map((s) => ({ seconds: s.seconds, colors: stepRgb(s) }));
    const base = leds?.colors ?? Array.from({ length: 9 }, () => [255, 45, 146] as RGB);
    return [{ seconds: 1, colors: base.map((c) => [...c] as RGB) }];
  });
  const isActive = $derived(leds?.effect === "custom");
  let elapsedMs = $state(0);
  onMount(() => {
    const start = performance.now();
    const timer = setInterval(() => (elapsedMs = performance.now() - start), 40);
    return () => clearInterval(timer);
  });
  const animation = $derived(leds ? { ...leds, effect: "custom" } : undefined);
  const totalSeconds = $derived(animation ? patternDuration(animation) : 1);
  const preview = $derived(animation
    ? patternPosition(animation, elapsedMs / 1000)
    : { index: 0, step: steps[0], next: steps[0], progress: 0, remaining: steps[0].seconds });
  const previewColors = $derived(animation ? patternFrame(animation, elapsedMs / 1000) : steps[0].colors);
  const patternSpeed = $derived(leds?.pattern_speed ?? 1);
  const patternMode = $derived(leds?.pattern_mode ?? "loop");
  const patternTransition = $derived(leds?.pattern_transition ?? "cut");
  const patternGradient = $derived(leds?.pattern_gradient ?? false);

  function savePattern(pattern: PatternStep[]) {
    updateConfig((c) => {
      c.leds = { ...migrateLeds(c.leds), pattern: pattern.map((s) => ({ seconds: s.seconds, colors: hexColors(s.colors) })) };
    });
  }
  function addToBoardEffects() {
    updateConfig((c) => {
      c.leds = { ...migrateLeds(c.leds), effect: "custom" };
    });
    onadd();
  }
  function togglePattern() {
    updateConfig((c) => {
      c.leds = { ...migrateLeds(c.leds), effect: isActive ? "off" : "custom" };
    });
  }
  function setPatternSettings(change: Partial<Pick<Leds, "pattern_speed" | "pattern_mode" | "pattern_transition" | "pattern_gradient">>) {
    updateConfig((c) => {
      c.leds = { ...migrateLeds(c.leds), ...change };
    });
  }
  function setPatternName(value: string) {
    updateConfig((c) => { c.leds = { ...migrateLeds(c.leds), pattern_name: value.slice(0, 24) }; });
  }
  function deletePattern() {
    if (!window.confirm("Eigenes Muster löschen? Das Muster wird zurückgesetzt.")) return;
    updateConfig((c) => {
      const current = migrateLeds(c.leds);
      c.leds = { ...current, effect: current.effect === "custom" ? "off" : current.effect,
        pattern: [{ seconds: 1, colors: "000000".repeat(9) }], pattern_name: "" };
    });
  }
  function applyTemplate(template: Template) {
    const pattern = template.mode === "all"
      ? template.palette.map((color) => ({ seconds: template.seconds, colors: Array.from({ length: 9 }, () => [...color] as RGB) }))
      : Array.from({ length: template.mode === "wave" ? 9 : 12 }, (_, step) => ({
          seconds: template.seconds,
          colors: Array.from({ length: 9 }, (_, key) => [...template.palette[(key - step + template.palette.length * 2) % template.palette.length]] as RGB),
        }));
    savePattern(pattern);
  }
  function setDuration(index: number, value: number) {
    const pattern = steps.map((s) => ({ seconds: s.seconds, colors: s.colors }));
    const numeric = Number(value);
    pattern[index].seconds = Math.max(0, Math.min(60, Math.round((Number.isFinite(numeric) ? numeric : 0) * 20) / 20));
    savePattern(pattern);
  }
  function setColor(stepIndex: number, keyIndex: number, value: string) {
    const pattern = steps.map((s) => ({ seconds: s.seconds, colors: [...s.colors] }));
    pattern[stepIndex].colors[keyIndex] = rgb(value);
    savePattern(pattern);
  }
  function addStep() {
    if (steps.length >= PATTERN_STEPS) return;
    const pattern = [...steps];
    pattern.push({ seconds: 1, colors: steps[steps.length - 1].colors.map((c) => [...c] as RGB) });
    savePattern(pattern);
  }
  function removeStep(index: number) {
    if (steps.length <= 1) return;
    savePattern(steps.filter((_, i) => i !== index));
  }
</script>

{#if !$appState?.config}
  <section class="empty-patterns">
    <span class="empty-icon"><Icon name="palette" size={24} /></span>
    <h2>LED-Muster</h2>
    <p>Verbinde dein MacroBoard, um ein eigenes Muster zu erstellen.</p>
  </section>
{:else if ($appState.proto ?? 0) < 11}
  <section class="empty-patterns">
    <span class="empty-icon"><Icon name="palette" size={24} /></span>
    <h2>LED-Muster</h2>
    <p>Eigene Muster brauchen Firmware 0.16 – unter Optionen → Board aktualisieren.</p>
  </section>
{:else}
  <main class="patterns">
    <header class="intro">
      <span class="intro-icon"><Icon name="palette" size={25} /></span>
      <div class="intro-copy">
        <h2>LED-Muster</h2>
        <p>Lege fest, welche Farbe jede Taste in jedem Schritt hat.</p>
      </div>
      <button class="pattern-toggle" class:is-active={isActive} onclick={togglePattern}>
        <Icon name={isActive ? "stop" : "play"} />{isActive ? "Muster ausschalten" : "Muster aktivieren"}
      </button>
    </header>

    <section class="name-row" aria-label="Muster benennen">
      <label for="pattern-name">Name des Musters</label>
      <input id="pattern-name" maxlength="24" value={leds?.pattern_name ?? ""} placeholder="z. B. Komet" onchange={(e) => setPatternName(e.currentTarget.value.trim())} />
      <button class="delete-pattern" onclick={deletePattern}><Icon name="trash" />Muster löschen</button>
    </section>

    <section class="template-section" aria-label="Muster-Vorlagen">
      <div class="template-heading"><h3>Schnell starten</h3><span>Vorlage anklicken, fertig</span></div>
      <div class="template-grid">
        {#each TEMPLATES as template}
          <button class="template-card" onclick={() => applyTemplate(template)}>
            <span class="template-colors">
              {#each template.palette.slice(0, 5) as color}
                <i style="--swatch:{hex(color)}"></i>
              {/each}
            </span>
            <span class="template-copy"><b>{template.name}</b><small>{template.note}</small></span>
            <Icon name="chev" />
          </button>
        {/each}
      </div>
    </section>

    <section class="animation-settings" aria-label="Animationseinstellungen">
      <div class="settings-title">
        <div><h3>Animation einstellen</h3><span>Jede Option lässt sich einzeln ändern</span></div>
        <button class="add-to-effects" onclick={addToBoardEffects}><Icon name="plus" />Zu Effekte · ganzes Board hinzufügen</button>
      </div>
      <label class="speed-setting">
        <span><b>Tempo</b><small>Langsam bis sehr schnell</small></span>
        <input aria-label="Animationstempo" type="range" min="0.25" max="3" step="0.05" value={patternSpeed}
          oninput={(e) => setPatternSettings({ pattern_speed: Number(e.currentTarget.value) })} />
        <output>{patternSpeed.toFixed(2)}×</output>
      </label>
      <div class="settings-row">
        <div class="choice-setting"><span><b>Farbwechsel</b><small>Direkt oder weich überblenden</small></span>
          <div class="seg" role="group" aria-label="Farbwechsel">
            <button class:is-on={patternTransition === "cut"} aria-pressed={patternTransition === "cut"} onclick={() => setPatternSettings({ pattern_transition: "cut" })}>Direkt</button>
            <button class:is-on={patternTransition === "fade"} aria-pressed={patternTransition === "fade"} onclick={() => setPatternSettings({ pattern_transition: "fade" })}>Weich</button>
          </div>
        </div>
        <div class="choice-setting"><span><b>Abfolge</b><small>Wiederholung der Layer</small></span>
          <div class="seg" role="group" aria-label="Abfolge">
            <button class:is-on={patternMode === "loop"} aria-pressed={patternMode === "loop"} onclick={() => setPatternSettings({ pattern_mode: "loop" })}>Schleife</button>
            <button class:is-on={patternMode === "pingpong"} aria-pressed={patternMode === "pingpong"} onclick={() => setPatternSettings({ pattern_mode: "pingpong" })}>Pendel</button>
          </div>
        </div>
      </div>
      <label class="gradient-setting">
        <input type="checkbox" checked={patternGradient} onchange={(e) => setPatternSettings({ pattern_gradient: e.currentTarget.checked })} />
        <span><b>Farbverlauf zwischen den Tasten</b><small>Farbe von Taste 1 bis Taste 9 weich verteilen</small></span>
      </label>
      {#if patternGradient}<p class="gradient-hint">Wähle in jedem Layer die Startfarbe bei Taste 1 und die Zielfarbe bei Taste 9. Die Farben dazwischen entstehen automatisch.</p>{/if}
    </section>

    <div class="steps-head">
      <div><b>{steps.length} Layer</b><span> · {totalSeconds.toFixed(totalSeconds % 1 ? 1 : 0)} s pro Runde</span></div>
      <span>Alle Tastenfarben sind einzeln einstellbar</span>
    </div>

    <section class="preview-card" aria-label="Animierte LED-Vorschau">
      <div class="preview-info">
        <span class="eyebrow"><i></i>LIVE-VORSCHAU</span>
        <strong>Layer {preview.index + 1} <small>/ {steps.length}</small></strong>
        <span class="preview-time">Nächster Wechsel in {preview.remaining.toFixed(1)} s</span>
        <div class="progress"><i style="width:{Math.round(preview.progress * 100)}%"></i></div>
      </div>
      <div class="preview-board">
        {#each previewColors as color, key}
          <span class="preview-led" aria-label="Taste {key + 1}" style="--led:{hex(color)}"></span>
        {/each}
      </div>
    </section>

    <div class="step-list">
      {#each steps as step, i (i)}
        <section class="step-card">
          <div class="step-top">
            <span class="step-number">{String(i + 1).padStart(2, "0")}</span>
            <div class="step-title"><h3>Layer {i + 1}</h3><span>{secondsLabel(step.seconds)} s</span></div>
            <label class="duration">Dauer
              <span class="duration-input"><input aria-label="Dauer Layer {i + 1} in Sekunden" type="number" min="0" max="60" step="0.05" value={step.seconds}
                onchange={(e) => setDuration(i, Number(e.currentTarget.value))} /><em>Sek.</em></span>
            </label>
            {#if steps.length > 1}
              <button class="remove" aria-label="Layer {i + 1} entfernen" title="Layer entfernen" onclick={() => removeStep(i)}><Icon name="trash" /></button>
            {/if}
          </div>
          <div class="key-colors">
            {#each Array.from({ length: 9 }, (_, key) => key) as key}
              {@const color = step.colors[key]}
              <label class="key-color" style="--key-color:{hex(color)}" title="Taste {key + 1}: {hex(color)}">
                <span class="key-number">{key + 1}</span>
                <span class="color-dot" style="--key-color:{hex(color)}"><input type="color" aria-label="Layer {i + 1}, Taste {key + 1}" title={patternGradient && key > 0 && key < 8 ? "Wird durch den Farbverlauf festgelegt" : undefined} disabled={patternGradient && key > 0 && key < 8} value={hex(color)}
                  onchange={(e) => setColor(i, key, e.currentTarget.value)} /></span>
              </label>
            {/each}
          </div>
        </section>
      {/each}
    </div>

    <button class="add-step" disabled={steps.length >= PATTERN_STEPS} onclick={addStep}>
      <span class="add-icon"><Icon name="plus" /></span>
      <span><b>Layer hinzufügen</b><small>Kopiert die Farben des letzten Layers</small></span>
    </button>
  </main>
{/if}

<style>
  .patterns { width:min(920px, 100%); margin:0 auto; display:grid; gap:18px; }
  .intro { display:flex; align-items:center; gap:14px; padding:4px 2px 8px; }
  .intro-icon,.empty-icon { width:48px; height:48px; display:grid; place-items:center; flex:none; color:var(--accent); border:1px solid color-mix(in srgb,var(--accent) 25%,var(--border)); border-radius:16px; background:color-mix(in srgb,var(--accent) 10%,var(--surface)); }
  .intro-copy { flex:1; min-width:0; }
  h2 { margin:0; font-size:20px; letter-spacing:-.025em; }
  .intro-copy p,.empty-patterns p { margin:5px 0 0; color:var(--text-dim); font-size:13px; }
  .pattern-toggle { display:flex; align-items:center; gap:8px; padding:9px 14px; border:1px solid var(--border); border-radius:999px; color:var(--text-dim); background:var(--surface); font-size:11px; font-weight:600; white-space:nowrap; }
  .pattern-toggle:hover { border-color:var(--accent); color:var(--text); }
  .pattern-toggle.is-active { border-color:color-mix(in srgb,var(--bad) 50%,var(--border)); color:var(--bad); background:color-mix(in srgb,var(--bad) 7%,var(--surface)); }
  .pattern-toggle :global(.ico) { width:14px; height:14px; }
  .name-row { display:flex; align-items:center; gap:12px; padding:12px 14px; border:1px solid var(--border); border-radius:16px; background:var(--surface); }
  .name-row label { color:var(--text-dim); font-size:11px; font-weight:600; white-space:nowrap; }
  .name-row input { flex:1; min-width:0; padding:9px 11px; border:1px solid var(--border); border-radius:11px; outline:none; background:var(--surface-2); color:var(--text); font:12px var(--font); }
  .name-row input:focus { border-color:var(--accent); }
  .delete-pattern { display:flex; align-items:center; gap:6px; padding:8px 10px; border:1px solid color-mix(in srgb,var(--bad) 35%,var(--border)); border-radius:999px; background:color-mix(in srgb,var(--bad) 7%,var(--surface)); color:var(--bad); font-size:10px; font-weight:650; white-space:nowrap; }
  .delete-pattern:hover { background:color-mix(in srgb,var(--bad) 14%,var(--surface)); }
  .delete-pattern :global(.ico) { width:13px; height:13px; }
  .template-section { display:grid; gap:9px; }
  .template-heading { display:flex; align-items:baseline; justify-content:space-between; gap:10px; padding:0 3px; }
  .template-heading h3 { margin:0; font-size:13px; }
  .template-heading span { color:var(--text-dim); font-size:10px; }
  .template-grid { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:8px; }
  .template-card { min-width:0; display:flex; align-items:center; gap:10px; padding:10px; border:1px solid var(--border); border-radius:14px; background:var(--surface); color:var(--text); text-align:left; cursor:pointer; transition:border-color .15s,background .15s,transform .15s; }
  .template-card:hover { border-color:var(--accent); background:var(--surface-2); transform:translateY(-1px); }
  .template-colors { width:24px; display:grid; grid-template-columns:repeat(2,8px); gap:3px; flex:none; }
  .template-colors i { width:8px; height:8px; border-radius:50%; background:var(--swatch); box-shadow:0 0 6px color-mix(in srgb,var(--swatch) 50%,transparent); }
  .template-copy { min-width:0; flex:1; }
  .template-copy b,.template-copy small { display:block; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .template-copy b { font-size:11px; }
  .template-copy small { margin-top:3px; color:var(--text-dim); font-size:9px; }
  .template-card :global(.ico) { width:13px; height:13px; flex:none; color:var(--text-dim); transform:rotate(-90deg); }
  .animation-settings { display:grid; gap:14px; padding:16px; border:1px solid var(--border); border-radius:18px; background:var(--surface); }
  .settings-title { display:flex; align-items:baseline; justify-content:space-between; gap:10px; }
  .settings-title h3 { margin:0; font-size:13px; }
  .add-to-effects { display:flex; align-items:center; gap:7px; padding:8px 12px; border:1px solid color-mix(in srgb,var(--accent) 45%,var(--border)); border-radius:999px; background:color-mix(in srgb,var(--accent) 9%,var(--surface)); color:var(--accent); font-size:10px; font-weight:700; white-space:nowrap; }
  .add-to-effects:hover { border-color:var(--accent); background:color-mix(in srgb,var(--accent) 16%,var(--surface)); }
  .add-to-effects :global(.ico) { width:14px; height:14px; }
  .settings-title span,.speed-setting small,.choice-setting small,.gradient-setting small { display:block; color:var(--text-dim); font-size:10px; }
  .speed-setting { display:grid; grid-template-columns:145px 1fr 46px; align-items:center; gap:14px; }
  .speed-setting b,.choice-setting b,.gradient-setting b { display:block; font-size:11px; }
  .speed-setting input { width:100%; accent-color:var(--accent); }
  .speed-setting output { color:var(--accent); font-size:12px; font-weight:700; text-align:right; font-variant-numeric:tabular-nums; }
  .settings-row { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:14px; }
  .choice-setting { min-width:0; display:flex; align-items:center; justify-content:space-between; gap:12px; padding-top:12px; border-top:1px solid var(--border); }
  .choice-setting .seg { flex:none; }
  .choice-setting .seg button { min-width:60px; padding:0 9px; }
  .gradient-setting { display:flex; align-items:center; gap:10px; padding-top:12px; border-top:1px solid var(--border); cursor:pointer; }
  .gradient-setting input { width:16px; height:16px; margin:0; accent-color:var(--accent); }
  .gradient-hint { margin:-8px 0 0 26px; color:var(--text-dim); font-size:10px; }
  .steps-head { display:flex; align-items:center; justify-content:space-between; gap:12px; padding:0 3px; color:var(--text-dim); font-size:12px; }
  .steps-head b { color:var(--text); font-size:13px; }
  .preview-card { display:flex; align-items:center; justify-content:space-between; gap:20px; padding:16px 18px; border:1px solid var(--border); border-radius:18px; background:linear-gradient(135deg,color-mix(in srgb,var(--accent) 9%,var(--surface)),var(--surface)); }
  .preview-info { flex:1; min-width:0; display:grid; gap:7px; }
  .eyebrow { display:flex; align-items:center; gap:7px; color:var(--text-dim); font-size:9px; font-weight:800; letter-spacing:.12em; }
  .eyebrow i { width:7px; height:7px; border-radius:50%; background:var(--ok); box-shadow:0 0 9px var(--ok); }
  .preview-info strong { font-size:17px; }
  .preview-info strong small { color:var(--text-dim); font-size:12px; font-weight:500; }
  .preview-time { color:var(--text-dim); font-size:11px; }
  .progress { height:5px; overflow:hidden; border-radius:99px; background:var(--surface-2); }
  .progress i { display:block; height:100%; border-radius:inherit; background:var(--accent-grad); }
  .preview-board { display:grid; grid-template-columns:repeat(3,25px); gap:6px; padding:10px; border:1px solid var(--border); border-radius:14px; background:var(--plate); }
  .preview-led { width:25px; height:25px; border-radius:8px; background:var(--led); box-shadow:0 0 13px color-mix(in srgb,var(--led) 50%,transparent), inset 0 0 0 1px #ffffff35; transition:background-color .12s,box-shadow .12s; }
  .step-list { display:grid; gap:12px; }
  .step-card { padding:16px 18px 18px; border:1px solid var(--border); border-radius:18px; background:var(--surface); box-shadow:0 5px 18px #0002; }
  .step-top { display:flex; align-items:center; gap:12px; min-height:42px; }
  .step-number { width:36px; height:36px; display:grid; place-items:center; border-radius:12px; background:color-mix(in srgb,var(--accent) 14%,var(--surface-2)); color:var(--accent); font-size:12px; font-weight:800; font-variant-numeric:tabular-nums; }
  .step-title { flex:1; }
  .step-title h3 { margin:0; font-size:14px; }
  .step-title span { display:block; margin-top:2px; color:var(--text-dim); font-size:11px; }
  .duration { display:flex; align-items:center; gap:9px; color:var(--text-dim); font-size:11px; }
  .duration-input { display:flex; align-items:center; gap:5px; padding:4px 8px; border:1px solid var(--border); border-radius:10px; background:var(--surface-2); }
  .duration-input input { width:34px; padding:0; border:0; outline:0; background:transparent; color:var(--text); font:600 14px var(--font); text-align:right; }
  .duration-input em { color:var(--text-dim); font-size:10px; font-style:normal; }
  .remove { width:32px; height:32px; display:grid; place-items:center; border:1px solid transparent; border-radius:10px; background:transparent; color:var(--text-dim); cursor:pointer; }
  .remove:hover { border-color:color-mix(in srgb,var(--bad) 40%,var(--border)); color:var(--bad); background:color-mix(in srgb,var(--bad) 8%,var(--surface)); }
  .remove :global(.ico) { width:15px; height:15px; }
  .key-colors { display:grid; grid-template-columns:repeat(3,minmax(58px,1fr)); gap:8px; width:min(100%,330px); margin:16px auto 0; padding:12px; border:1px solid var(--border); border-radius:16px; background:var(--plate); }
  .key-color { position:relative; aspect-ratio:1.18; display:grid; place-items:center; overflow:hidden; border:1px solid color-mix(in srgb,var(--key-color) 42%,var(--border)); border-radius:14px; background:radial-gradient(ellipse at 50% 80%,color-mix(in srgb,var(--key-color) 26%,transparent),transparent 75%),var(--surface-2); box-shadow:inset 0 1px 0 #ffffff10; cursor:pointer; transition:border-color .15s,transform .15s,background-color .15s; }
  .key-color:hover { border-color:var(--key-color); transform:translateY(-1px); }
  .key-number { position:absolute; top:8px; left:9px; color:var(--text-dim); font-size:11px; font-weight:700; }
  .color-dot { position:relative; width:30px; height:30px; overflow:hidden; border:2px solid color-mix(in srgb,var(--key-color) 70%,white); border-radius:50%; background:var(--key-color); box-shadow:0 0 16px color-mix(in srgb,var(--key-color) 50%,transparent); }
  .color-dot input { position:absolute; inset:-8px; width:40px; height:40px; opacity:0; cursor:pointer; }
  .add-step { width:100%; display:flex; align-items:center; gap:12px; padding:12px 15px; border:1px dashed color-mix(in srgb,var(--accent) 45%,var(--border)); border-radius:16px; background:color-mix(in srgb,var(--accent) 5%,var(--surface)); color:var(--text); text-align:left; cursor:pointer; transition:background .15s,border-color .15s; }
  .add-step:hover { border-color:var(--accent); background:color-mix(in srgb,var(--accent) 10%,var(--surface)); }
  .add-step:disabled { opacity:.45; cursor:default; }
  .add-icon { width:34px; height:34px; display:grid; place-items:center; border-radius:11px; background:var(--accent-grad); color:var(--on-accent); }
  .add-icon :global(.ico) { width:17px; height:17px; }
  .add-step b,.add-step small { display:block; }
  .add-step b { font-size:12px; }
  .add-step small { margin-top:3px; color:var(--text-dim); font-size:10px; }
  .empty-patterns { width:min(560px,100%); min-height:300px; margin:auto; display:flex; flex-direction:column; align-items:center; justify-content:center; text-align:center; }
  .empty-patterns h2 { margin-top:14px; }
  @media (max-width:760px) { .intro { flex-wrap:wrap; } .pattern-toggle { margin-left:62px; } .name-row { flex-wrap:wrap; } .name-row input { flex-basis:55%; } .delete-pattern { margin-left:auto; } .template-grid { grid-template-columns:1fr; } .settings-row { grid-template-columns:1fr; } .settings-title { align-items:flex-start; flex-direction:column; } .speed-setting { grid-template-columns:1fr 42px; gap:8px; } .speed-setting span { grid-column:1/-1; } .steps-head span { display:none; } }
</style>
