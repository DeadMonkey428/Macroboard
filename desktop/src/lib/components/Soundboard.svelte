<script lang="ts">
  // Sounds-Seite: alle Sounds als Kacheln – suchen, probehören, verwalten.
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open } from "@tauri-apps/plugin-dialog";
  import { appState, lastError, setAction, type Sound } from "$lib/store";
  import { filterSounds, keysFor } from "$lib/soundboard";
  import { slotLabel } from "$lib/keymap";
  import Icon from "./Icon.svelte";

  const lib = $derived($appState?.sounds ?? { sounds: [], master: 1 });
  const actions = $derived($appState?.actions.keys ?? {});
  let query = $state("");
  let sort: "name" | "new" = $state("name");
  let editId: string | null = $state(null);
  let playing: string[] = $state([]);
  const shown = $derived(filterSounds(lib.sounds, query, sort));
  const pct = (v: number) => Math.round(v * 100);

  const run = (p: Promise<unknown>) => p.catch((e) => lastError.set(String(e)));

  // Zweitgerät (virtuelles Mikro): Liste beim Öffnen der Seite holen
  let devices: string[] = $state([]);
  $effect(() => {
    invoke<string[]>("output_devices").then((d) => (devices = d), () => {});
  });

  // Laufende Sounds abfragen, solange die Seite offen ist (Fehler still – nur Anzeige)
  $effect(() => {
    let alive = true;
    const tick = () => invoke<string[]>("playing_sounds").then((p) => alive && (playing = p), () => {});
    tick();
    const t = setInterval(tick, 300);
    return () => {
      alive = false;
      clearInterval(t);
    };
  });

  async function toggle(s: Sound) {
    const on = await invoke<boolean>("play_sound", { id: s.id }).catch((e) => (lastError.set(String(e)), false));
    playing = on ? [...playing, s.id] : playing.filter((x) => x !== s.id);
  }

  async function add() {
    const files = await open({
      multiple: true,
      title: "Sounds hinzufügen",
      filters: [{ name: "Audio", extensions: ["mp3", "wav", "ogg", "flac"] }],
    });
    if (files?.length) run(invoke("add_sounds", { paths: files }));
  }

  function rename(s: Sound, name: string) {
    if (!name.trim() || name.trim() === s.name) return;
    run(invoke("update_sound", { id: s.id, name: name.trim() }));
    // Tasten mit diesem Sound zeigen den neuen Namen (Board-Abbild, OLED)
    for (const k of keysFor(actions, s.id)) setAction(k, { ...actions[k], label: name.trim() });
  }

  async function remove(s: Sound) {
    const used = keysFor(actions, s.id).length;
    const ok = await ask(
      `„${s.name}“ löschen?` + (used ? `\n\n${used === 1 ? "Eine Taste spielt" : `${used} Tasten spielen`} ihn ab – sie werden geleert.` : ""),
      { title: "Sound löschen", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" },
    );
    if (!ok) return;
    editId = null;
    run(invoke("remove_sound", { id: s.id }));
  }
</script>

<div class="row wrap" style="gap:12px;margin-bottom:14px">
  <div class="search">
    <Icon name="search" />
    <input class="input" aria-label="Sounds suchen" placeholder="Suchen …" bind:value={query} />
  </div>
  <div class="seg" role="group" aria-label="Sortierung">
    <button class:is-on={sort === "new"} aria-pressed={sort === "new"} onclick={() => (sort = "new")}>Neueste</button>
    <button class:is-on={sort === "name"} aria-pressed={sort === "name"} onclick={() => (sort = "name")}>A–Z</button>
  </div>
  <div class="row" style="margin-left:auto">
    <button class="btn" onclick={() => { run(invoke("stop_sounds")); playing = []; }}><Icon name="stop" />Alle stoppen</button>
    <button class="btn btn-primary" onclick={add}><Icon name="plus" />Sounds hinzufügen</button>
  </div>
</div>

<div class="sb-bar">
  <label class="row ctx-sub" for="out"><Icon name="mic" />Auch abspielen auf</label>
  <select id="out" class="select" style="flex:0 1 300px" value={lib.mirror ?? ""}
    onchange={(e) => run(invoke("set_sound_mirror", { device: e.currentTarget.value || null }))}>
    <option value="">— nur Lautsprecher —</option>
    {#each devices as d}<option value={d}>{d}</option>{/each}
    {#if lib.mirror && !devices.includes(lib.mirror)}<option value={lib.mirror}>{lib.mirror} (nicht verbunden)</option>{/if}
  </select>
  <button class="tip" aria-label="Hilfe zur Ausgabe" data-tip="Für Discord/Teams einen Eingang von Voicemeeter oder VB-Cable („CABLE Input“) wählen – dein Voice-Chat hört die Sounds dann mit."><Icon name="info" /></button>
  <div class="row" style="margin-left:auto">
    <span style="color:var(--text-dim);display:grid"><Icon name="vol" /></span>
    <label class="sr" for="mv">Gesamtlautstärke</label>
    <input id="mv" type="range" min="0" max="1" step="0.05" value={lib.master} style="width:140px"
      onchange={(e) => run(invoke("set_sound_master", { volume: Number(e.currentTarget.value) }))} />
    <output class="ctx-sub" style="width:40px;font-family:var(--font-mono)">{pct(lib.master)} %</output>
  </div>
</div>

{#if !lib.sounds.length}
  <div class="empty">
    <Icon name="music" />
    <b>Noch keine Sounds</b>
    <span>MP3, WAV, OGG oder FLAC hierher ziehen oder hinzufügen. Danach eine Taste wählen → Aktion „Sounds“.</span>
    <button class="btn btn-primary" onclick={add}><Icon name="plus" />Sounds hinzufügen</button>
  </div>
{:else if !shown.length}
  <div class="empty"><Icon name="search" /><b>Keine Treffer</b><span>Kein Sound passt zu „{query.trim()}“.</span></div>
{:else}
  <div class="sb-grid">
    {#each shown as s (s.id)}
      {@const on = playing.includes(s.id)}
      {@const keys = keysFor(actions, s.id)}
      <div class="snd" class:is-playing={on}>
        <div class="snd-top">
          <button class="play" aria-label="{s.name} {on ? 'stoppen' : 'abspielen'}" onclick={() => toggle(s)}><Icon name={on ? "stop" : "play"} /></button>
          <div style="flex:1;min-width:0">
            <div class="snd-name grow" title={s.name}>{s.name}</div>
            <div class="ctx-sub">{pct(s.volume)} %</div>
          </div>
          {#if on}<span class="eq" aria-hidden="true"><i></i><i></i><i></i><i></i></span>{/if}
          <button class="btn btn-sm btn-icon btn-ghost" aria-label="{s.name} bearbeiten" onclick={() => (editId = editId === s.id ? null : s.id)}><Icon name="edit" /></button>
        </div>
        <div class="snd-meta">
          {#each keys as k}<span class="tag tag-acc">{slotLabel(k)}</span>{/each}
          {#if !keys.length}<span class="tag">keiner Taste zugewiesen</span>{/if}
        </div>
        {#if editId === s.id}
          <div class="snd-edit">
            <input class="input" style="flex:none" aria-label="Name" value={s.name} onchange={(e) => rename(s, e.currentTarget.value)} />
            <div class="slider" style="grid-template-columns:70px minmax(0,1fr) 40px"><span>Lautstärke</span>
              <input type="range" min="0" max="1" step="0.05" aria-label="Lautstärke" value={s.volume}
                onchange={(e) => run(invoke("update_sound", { id: s.id, volume: Number(e.currentTarget.value) }))} />
              <output>{pct(s.volume)}</output></div>
            <div class="row">
              <button class="btn btn-sm btn-danger" onclick={() => remove(s)}><Icon name="trash" />Löschen</button>
              <button class="btn btn-sm" style="margin-left:auto" onclick={() => (editId = null)}>Fertig</button>
            </div>
          </div>
        {/if}
      </div>
    {/each}
    <button class="drop" onclick={add}><Icon name="upload" /><span>Audiodateien hierher ziehen</span><span class="tag">MP3 · WAV · OGG · FLAC</span></button>
  </div>
{/if}
