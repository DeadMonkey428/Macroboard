<script lang="ts">
  // Reiter „Makro“: Schritte nacheinander – Tasten (über das Board), Text (am PC getippt), Warten.
  import { keyLayout, type Step } from "$lib/store";
  import { comboLabel } from "$lib/keys";
  import { Recorder } from "$lib/recorder";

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
</script>

<div class="macro">
  <input type="text" placeholder="Name (optional, steht auf der Taste)" bind:value={name} onchange={() => set(steps)} />
  {#if !steps.length && recAt === null}
    <p class="hint">Noch leer. Schritte laufen nacheinander ab: Tasten drücken, Text tippen, warten.</p>
  {/if}
  <ol>
    {#each steps as s, i}
      <li>
        {#if "keys" in s}
          <span class="kind">⌨</span>
          <button class="combo" class:rec={recAt === i} onclick={() => record(i)} title="Neu aufnehmen">
            {recAt === i ? (rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …") : comboLabel(s.keys, $keyLayout)}
          </button>
        {:else if "text" in s}
          <span class="kind">✎</span>
          <textarea rows="1" value={s.text} placeholder="Text, der getippt wird"
            onchange={(e) => patch(i, { text: e.currentTarget.value })}></textarea>
        {:else}
          <span class="kind">⏱</span>
          <input type="number" min="0" max="10000" step="50" value={s.wait}
            onchange={(e) => patch(i, { wait: Math.min(10000, Math.max(0, Math.round(Number(e.currentTarget.value) || 0))) })} />
          <span class="unit">ms</span>
        {/if}
        <span class="tools">
          <button disabled={i === 0} onclick={() => move(i, -1)} title="Nach oben">↑</button>
          <button disabled={i === steps.length - 1} onclick={() => move(i, 1)} title="Nach unten">↓</button>
          <button onclick={() => set(steps.filter((_, k) => k !== i))} title="Entfernen">✕</button>
        </span>
      </li>
    {/each}
    {#if recAt === steps.length}
      <li><span class="kind">⌨</span><span class="combo rec">{rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …"}</span></li>
    {/if}
  </ol>
  <div class="row">
    {#if recAt !== null}
      <button class="primary" onclick={() => { recorder.stop(); stopListening(); }}>■ Übernehmen</button>
      <button onclick={cancel}>Abbrechen</button>
    {:else}
      <button disabled={steps.length >= MAX} onclick={() => record(steps.length)}>+ ⌨ Tasten</button>
      <button disabled={steps.length >= MAX} onclick={() => set([...steps, { text: "" }])}>+ ✎ Text</button>
      <button disabled={steps.length >= MAX} onclick={() => set([...steps, { wait: 200 }])}>+ ⏱ Warten</button>
    {/if}
  </div>
  <p class="hint">Text wird am PC getippt (jedes Tastaturlayout, auch Umlaute/Emoji). Tasten sendet das Board – auch Win-Kombinationen.</p>
</div>

<style>
  .macro { display: flex; flex-direction: column; gap: 8px; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 6px; }
  .kind { width: 18px; text-align: center; }
  .combo {
    flex: 1; text-align: left; font-family: var(--font-mono); font-size: 13px; padding: 6px 10px;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm);
  }
  .combo.rec { border-color: var(--accent-2); box-shadow: 0 0 10px rgba(255, 46, 136, 0.4); }
  textarea { flex: 1; resize: vertical; min-height: 30px; font: inherit; }
  input[type="number"] { width: 90px; }
  .unit { color: var(--text-dim); font-size: 12px; flex: 1; }
  .tools { display: flex; gap: 2px; }
  .tools button { padding: 2px 7px; font-size: 12px; }
  .row { display: flex; gap: 6px; flex-wrap: wrap; }
  .row button { font-size: 12px; padding: 6px 10px; }
  .hint { margin: 0; }
</style>
