<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { appState, keyLayout, oledEditor, setAction, updateConfig, type Action, type KeyEntry } from "$lib/store";
  import { CONSUMER, HID_NAMES, comboLabel, fits } from "$lib/keys";
  import { Recorder } from "$lib/recorder";
  import { APPS, activeApp, isAppEntry, isMicKey, isSoundKey, type App } from "$lib/apps";
  import SoundLibrary from "./SoundLibrary.svelte";
  import ProgramList from "./ProgramList.svelte";

  let { index, onopensounds }: { index: number; onopensounds?: () => void } = $props();

  const MODS: [number, string][] = [
    [224, "Strg L"], [228, "Strg R"], [225, "Shift L"], [229, "Shift R"],
    [226, "Alt"], [230, "AltGr"], [227, "Win L"], [231, "Win R"],
  ];
  const KEY_LIST = Object.entries(HID_NAMES)
    .map(([c, n]) => [Number(c), n] as [number, string])
    .filter(([c]) => c < 224)
    .sort((a, b) => a[0] - b[0]);

  const entry: KeyEntry = $derived($appState?.config?.keys[index] ?? { type: "none" });
  const action: Action | undefined = $derived($appState?.actions.keys[String(index)]);
  const codes: number[] = $derived(entry.type === "combo" ? entry.codes : []);

  function setEntry(e: KeyEntry) {
    updateConfig((c) => (c.keys[index] = e));
  }
  function setCodes(next: number[]) {
    setEntry(next.length ? { type: "combo", codes: next } : { type: "none" });
  }
  function toggleMod(m: number) {
    if (codes.includes(m)) setCodes(codes.filter((c) => c !== m));
    else if (fits(codes, m)) setCodes([m, ...codes]);
  }
  // Auswahl fügt die Taste sofort hinzu (vorher brauchte es zusätzlich „+ Taste“ – leicht übersehen)
  function addKey(e: Event) {
    const sel = e.currentTarget as HTMLSelectElement;
    const pick = Number(sel.value);
    sel.value = "";
    if (pick && fits(codes, pick)) setCodes([...codes, pick]);
  }

  // --- Aufnehmen über die physische Tastenposition (Logik in recorder.ts, getestet) ---
  let recording = $state(false);
  let rec: number[] = $state([]);
  let recIndex = 0; // Taste, für die gerade aufgenommen wird (gesetzt in startRecording)
  const recorder = new Recorder((codes) => updateConfig((c) => (c.keys[recIndex] = { type: "combo", codes })));

  function sync() {
    recording = recorder.active;
    rec = recorder.codes;
    if (!recording) detach();
  }
  function onKey(e: KeyboardEvent) {
    if (recorder.key(e.type as "keydown" | "keyup", e.code, e.repeat)) {
      e.preventDefault(); // auch Esc/Tab/Alt gehören zur Kombination
      e.stopPropagation();
    }
    sync();
  }
  function detach() {
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
  }
  function startRecording() {
    recIndex = index;
    recorder.start();
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    sync();
  }
  function stopRecording() {
    recorder.stop();
    sync();
  }
  function cancelRecording() {
    recorder.cancel();
    sync();
  }
  $effect(() => {
    index; // andere Taste gewählt → laufende Aufnahme verwerfen (nie auf die neue Taste schreiben)
    return cancelRecording;
  });

  /** Reiter wechseln: Aufnahme abbrechen, dann Art setzen. */
  // Reiter „Sounds“ angeklickt, aber noch kein Sound gewählt (Taste bleibt bis zur Wahl unverändert)
  let soundTab = $state(false);
  $effect(() => {
    index;
    soundTab = false;
  });
  const sound = $derived(isSoundKey(entry, action) || soundTab);
  function choose(e: KeyEntry) {
    cancelRecording();
    soundTab = false;
    // Wechsel von Sound zu Applikationen: die Sound-Aktion gehört nicht zum Programm-Reiter
    // auch eine liegengebliebene (z. B. nach dem Aufnehmen einer Kombination), sonst käme sie mit „host“ zurück
    if (action?.kind === "sound" || action?.kind === "mic") setAction(index, null);
    setEntry(e);
  }

  // --- Programm öffnen ---
  let target = $state("");
  let args = $state("");
  let label = $state("");
  // Nur neu befüllen, wenn sich Taste oder Aktion *inhaltlich* ändern – jedes Zustands-Update aus Rust
  // liefert ein neues Objekt, das sonst halb eingetippten Text überschreiben würde.
  const actionKey = $derived(`${index}|${JSON.stringify(action ?? null)}`);
  $effect(() => {
    const a = JSON.parse(actionKey.slice(actionKey.indexOf("|") + 1)) as Action | null;
    target = a?.target ?? "";
    args = a?.args ?? "";
    label = a?.label ?? "";
  });
  function saveAction() {
    if (entry.type !== "host") setEntry({ type: "host" });
    setAction(index, target.trim() ? { kind: "open", target: target.trim(), args, label: label.trim() } : null);
  }
  async function browse() {
    const f = await open({ multiple: false, directory: false, title: "Programm oder Datei wählen" });
    if (typeof f === "string") {
      target = f;
      saveAction();
    }
  }
  function pickApp(app: App) {
    target = app.target;
    args = "";
    label = "";
    saveAction();
  }
  const app = $derived(activeApp(entry, action));
  const MEDIA = Object.entries(CONSUMER).filter(([c]) => Number(c) !== 402); // Rechner gehört zu den Applikationen
</script>

<section>
  <div class="head">
    <h3>Taste {index + 1}</h3>
    {#if $appState?.displays.includes(index)}
      <button class="oledbtn" onclick={() => oledEditor.set(index)}>🖼 OLED bearbeiten</button>
    {/if}
  </div>
  <div class="seg">
    <button class:active={recording || (!sound && entry.type === "combo")} onclick={() => { soundTab = false; if (entry.type !== "combo" && !recording) startRecording(); }}>⌨ Kombination</button>
    <button class:active={!recording && !sound && ((entry.type === "consumer" && !isAppEntry(entry)) || isMicKey(entry, action))} onclick={() => choose({ type: "consumer", code: 233 })}>🔊 Medien</button>
    <button class:active={!recording && !sound && isAppEntry(entry, action)} onclick={() => choose({ type: "host" })}>🚀 Applikationen</button>
    <button class:active={!recording && sound} onclick={() => { cancelRecording(); soundTab = true; }}>🎵 Sounds</button>
    <button class:active={!recording && !sound && entry.type === "none"} onclick={() => choose({ type: "none" })}>Nichts</button>
  </div>

  {#if recording || (!sound && entry.type === "combo")}
    <div class="combo" class:rec={recording}>
      {recording ? (rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …") : comboLabel(codes, $keyLayout)}
    </div>
    <div class="row">
      <button class="primary" onclick={recording ? stopRecording : startRecording}>
        {recording ? "■ Übernehmen" : "⏺ Aufnehmen"}
      </button>
      {#if recording}
        <button onclick={cancelRecording}>Abbrechen</button>
      {:else}
        <button onclick={() => setCodes([])}>Leeren</button>
      {/if}
    </div>
    <div class="row">
      {#if recording}<p class="hint">Kombination drücken. Bei Win-Kombinationen fängt Windows das Loslassen manchmal ab – dann „Übernehmen“.</p>{/if}
    </div>
    <p class="hint">Von Hand – für Kombinationen, die Windows abfängt (Win+D, Alt+Tab) und F13–F24:</p>
    <div class="chips">
      {#each MODS as [m, name]}
        <button class:active={codes.includes(m)} onclick={() => toggleMod(m)}>{name}</button>
      {/each}
    </div>
    <div class="row">
      <select onchange={addKey} value="">
        <option value="" disabled>+ Taste hinzufügen …</option>
        {#each KEY_LIST as [c, n]}<option value={c}>{n}</option>{/each}
      </select>
    </div>
  {:else if sound}
    <SoundLibrary selected={isSoundKey(entry, action) ? action?.target : undefined} onopen={onopensounds}
      onpick={(s) => { setEntry({ type: "host" }); setAction(index, { kind: "sound", target: s.id, args: "", label: s.name }); soundTab = false; }} />
  {:else if isAppEntry(entry, action)}
    <div class="apps">
      {#each APPS as a}
        <button class:active={app === a} onclick={() => pickApp(a)}><span>{a.icon}</span>{a.name}</button>
      {/each}
    </div>
    <ProgramList selected={action?.target} onpick={(p) => { target = p.path; args = ""; label = p.name; saveAction(); }} />
    <p class="hint">Oder eigenes Programm, Datei, Ordner oder Webadresse (auch per Ziehen aufs Board):</p>
    <div class="row">
      <input type="text" placeholder="Pfad, Ordner oder https://…" bind:value={target} onchange={saveAction} />
      <button onclick={browse}>Durchsuchen…</button>
    </div>
    <input type="text" placeholder="Startparameter (optional)" bind:value={args} onchange={saveAction} />
    <input type="text" placeholder="Anzeigename (optional)" bind:value={label} onchange={saveAction} />
    <p class="hint">Startet am PC, solange MacroBoard im Tray läuft.</p>
  {:else if entry.type === "consumer" || isMicKey(entry, action)}
    <div class="chips">
      {#each MEDIA as [c, n]}
        <button class:active={entry.type === "consumer" && entry.code === Number(c)} onclick={() => choose({ type: "consumer", code: Number(c) })}>{n}</button>
      {/each}
      <button class:active={isMicKey(entry, action)} title="Windows-Mikro stumm/an – Taste leuchtet rot, solange stumm"
        onclick={() => { setEntry({ type: "host" }); setAction(index, { kind: "mic", target: "", args: "", label: "" }); }}>🎤 Mikro stumm</button>
    </div>
    <p class="hint">Lauter und Leiser wiederholen sich beim Halten. „Stumm“ und „Mikro stumm“ leuchten rot, solange stumm (ab Firmware 0.10).</p>
  {:else}
    <p class="hint">Diese Taste tut nichts.</p>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; gap: 10px; }
  .seg { display: grid; grid-template-columns: repeat(5, 1fr); gap: 6px; }
  .seg button { padding: 8px 4px; font-size: 12px; }
  .combo {
    font-family: var(--font-mono);
    font-size: 16px;
    padding: 12px;
    text-align: center;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    min-height: 46px;
  }
  .combo.rec { border-color: var(--accent-2); box-shadow: 0 0 12px rgba(255, 46, 136, 0.4); }
  .row { display: flex; gap: 8px; align-items: center; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { padding: 4px 10px; font-size: 12px; border-radius: 999px; }
  .hint { margin: 0; }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .head h3 { margin: 0; }
  .oledbtn { padding: 4px 10px; font-size: 12px; border-radius: 999px; }
  .apps { display: grid; grid-template-columns: repeat(2, 1fr); gap: 6px; }
  .apps button { display: flex; align-items: center; gap: 8px; padding: 8px 10px; text-align: left; font-size: 13px; }
  .apps span { font-size: 16px; width: 20px; text-align: center; }
</style>
