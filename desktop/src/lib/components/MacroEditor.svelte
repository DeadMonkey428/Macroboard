<script lang="ts">
  // Makro: Schritte nacheinander – Tasten (über das Board), Text (am PC getippt), Warten.
  import { keyLayout, type Step } from "$lib/store";
  import { comboLabel } from "$lib/keys";
  import { Recorder } from "$lib/recorder";
  import Icon from "./Icon.svelte";

  let { steps, label, onchange }: { steps: Step[]; label: string; onchange: (steps: Step[], label: string) => void } = $props();
  const MAX = 50;

  let name = $state("");
  $effect(() => {
    name = label;
  });

  function set(next: Step[]) {
    onchange(next, name.trim());
  }
  function move(i: number, d: number) {
    const next = [...steps];
    [next[i], next[i + d]] = [next[i + d], next[i]];
    set(next);
  }
  function patch(i: number, s: Step) {
    set(steps.map((x, k) => (k === i ? s : x)));
  }

  // Tasten-Schritt aufnehmen (neu: at = steps.length)
  let recAt: number | null = $state(null);
  let rec: number[] = $state([]);
  const recorder = new Recorder((codes) => {
    const at = recAt ?? steps.length;
    set(at >= steps.length ? [...steps, { keys: codes }] : steps.map((x, k) => (k === at ? { keys: codes } : x)));
  });
  function onKey(e: KeyboardEvent) {
    if (recorder.key(e.type as "keydown" | "keyup", e.code, e.repeat)) {
      e.preventDefault();
      e.stopPropagation();
    }
    rec = recorder.codes;
    if (!recorder.active) stopListening();
  }
  function stopListening() {
    recAt = null;
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
  }
  function record(at: number) {
    recorder.start();
    recAt = at;
    rec = [];
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
  }
  function cancel() {
    recorder.cancel();
    stopListening();
  }
  $effect(() => cancel); // Reiter/Taste gewechselt → Aufnahme verwerfen
  const recLabel = () => (rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …");
</script>

<div class="card">
  <div class="sec-h"><span class="row" style="gap:4px">Schritte
    <button class="tip" aria-label="Hilfe zu Makros" data-tip="Schritte laufen nacheinander ab. Text tippt der PC (jedes Tastaturlayout, auch Umlaute/Emoji). Tasten sendet das Board – auch Win-Kombinationen."><Icon name="info" /></button></span>
  </div>
  <input class="input" style="flex:none" aria-label="Name des Makros" placeholder="Name (optional, steht auf der Taste)" bind:value={name} onchange={() => set(steps)} />
  {#if recAt !== null}
    <div class="rec"><span class="live" aria-hidden="true"></span>Aufnahme läuft – Kombination auf der PC-Tastatur drücken.</div>
  {/if}
  {#if !steps.length && recAt === null}
    <p class="hint">Noch leer. Schritte laufen nacheinander ab: Tasten drücken, Text tippen, warten.</p>
  {/if}
  {#each steps as s, i}
    <div class="step">
      <span class="step-n">{i + 1}</span>
      {#if "keys" in s}
        <span class="btn btn-sm step-kind"><Icon name="kbd" />Tasten</span>
        <button class="input combo-in" class:is-rec={recAt === i} onclick={() => record(i)} title="Neu aufnehmen">
          {recAt === i ? recLabel() : comboLabel(s.keys, $keyLayout)}
        </button>
      {:else if "text" in s}
        <span class="btn btn-sm step-kind"><Icon name="text" />Text</span>
        <input class="input" aria-label="Text, der getippt wird" placeholder="Text, der getippt wird" value={s.text}
          onchange={(e) => patch(i, { text: e.currentTarget.value })} />
      {:else}
        <span class="btn btn-sm step-kind"><Icon name="clock" />Warten</span>
        <input class="input" type="number" min="0" max="10000" step="50" aria-label="Wartezeit in ms" value={s.wait}
          onchange={(e) => patch(i, { wait: Math.min(10000, Math.max(0, Math.round(Number(e.currentTarget.value) || 0))) })} />
        <span class="ctx-sub">ms</span>
      {/if}
      <button class="btn btn-sm btn-icon btn-ghost" aria-label="Nach oben" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" /></button>
      <button class="btn btn-sm btn-icon btn-ghost" aria-label="Nach unten" disabled={i === steps.length - 1} onclick={() => move(i, 1)}><Icon name="down" /></button>
      <button class="btn btn-sm btn-icon btn-ghost btn-danger" aria-label="Schritt entfernen" onclick={() => set(steps.filter((_, k) => k !== i))}><Icon name="x" /></button>
    </div>
  {/each}
  {#if recAt === steps.length}
    <div class="step"><span class="step-n">{steps.length + 1}</span><span class="btn btn-sm step-kind"><Icon name="kbd" />Tasten</span><span class="input combo-in is-rec">{recLabel()}</span></div>
  {/if}
  <div class="row wrap">
    {#if recAt !== null}
      <button class="btn btn-sm btn-primary" onclick={() => { recorder.stop(); stopListening(); }}><Icon name="check" />Übernehmen</button>
      <button class="btn btn-sm" onclick={cancel}>Abbrechen</button>
    {:else}
      <button class="btn btn-sm" disabled={steps.length >= MAX} onclick={() => record(steps.length)}><Icon name="plus" />Tasten</button>
      <button class="btn btn-sm" disabled={steps.length >= MAX} onclick={() => set([...steps, { text: "" }])}><Icon name="plus" />Text</button>
      <button class="btn btn-sm" disabled={steps.length >= MAX} onclick={() => set([...steps, { wait: 200 }])}><Icon name="plus" />Warten</button>
    {/if}
  </div>
</div>

<style>
  .step-kind { pointer-events: none; }
  .combo-in { flex: 1; text-align: left; font-family: var(--font-mono); font-size: 12.5px; height: 30px; cursor: pointer; }
  .combo-in.is-rec { border-color: var(--accent); color: var(--accent); animation: pulse 1.2s infinite; }
  .rec { display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-radius: var(--radius-sm); border: 1px solid var(--bad);
    color: var(--bad); font-size: 12.5px; font-weight: 600; background: color-mix(in srgb, var(--bad) 8%, var(--surface-2)); }
</style>
