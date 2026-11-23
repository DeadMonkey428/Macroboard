<script lang="ts">
  // Welche Belegung bearbeitet wird: Standard (gespeichert im Board) oder ein Programm-Profil, Ebene 1/2.
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { addProfile, appState, current, editProfile, lastError, view, type Profile } from "$lib/store";

  const s = $derived($appState);
  const v8 = $derived((s?.proto ?? 0) >= 8);
  const profiles = $derived(s?.profiles ?? []);
  const p = $derived($current.profile);
  let newExe = $state("");

  // Profil weg (gelöscht) → zurück auf Standard
  $effect(() => {
    if ($view.profile && !profiles.some((x) => x.id === $view.profile)) view.update((v) => ({ ...v, profile: null }));
  });

  // optimistisch (wie Tasten-Änderungen): eine gleich folgende Tasten-Änderung baut darauf auf
  function save(next: Profile) {
    editProfile(next.id, (p) => Object.assign(p, next));
  }
  function pick(id: string) {
    view.update((v) => ({ ...v, profile: id || null }));
  }
  function create() {
    if (!s?.config) return;
    const id = Date.now().toString(36);
    const none = Array.from({ length: 9 }, () => ({ type: "none" as const }));
    // Start = Kopie der Standard-Belegung, damit nur die Unterschiede neu belegt werden müssen
    addProfile({
      id,
      name: s.last_exe ? s.last_exe.replace(/\.exe$/i, "") : `Profil ${profiles.length + 1}`,
      exes: s.last_exe ? [s.last_exe] : [],
      config: structuredClone({ keys: s.config.keys, layer: s.config.layer ?? none }),
      actions: structuredClone(s.actions),
    });
    pick(id);
  }
  async function remove() {
    if (!p) return;
    const ok = await ask(`Profil „${p.name}“ löschen?`, { title: "Profil löschen", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" });
    if (ok) invoke("delete_profile", { id: p.id }).catch((e) => lastError.set(String(e)));
  }
  function addExe(exe: string) {
    const e = exe.trim().toLowerCase();
    if (p && e && !p.exes.includes(e)) save({ ...p, exes: [...p.exes, e] });
    newExe = "";
  }
</script>

<section class="bar" inert={!v8}>
  <div class="row">
    <select value={$view.profile ?? ""} onchange={(e) => pick(e.currentTarget.value)} title="Welche Belegung du bearbeitest">
      <option value="">Standard{s?.active_profile ? "" : " ●"}</option>
      {#each profiles as x}<option value={x.id}>{x.name}{s?.active_profile === x.id ? " ●" : ""}</option>{/each}
    </select>
    <button onclick={create} title="Neues Profil (Kopie der Standard-Belegung)">+ Profil</button>
    <div class="layers">
      <button class:active={$view.layer === 0} onclick={() => view.update((v) => ({ ...v, layer: 0 }))}>Ebene 1</button>
      <button class:active={$view.layer === 1} onclick={() => view.update((v) => ({ ...v, layer: 1 }))}
        title="Gilt, solange eine Taste mit „⇧ Ebene 2“ gehalten wird">Ebene 2</button>
    </div>
  </div>

  {#if p}
    <div class="row">
      <input type="text" value={p.name} onchange={(e) => e.currentTarget.value.trim() && save({ ...p, name: e.currentTarget.value.trim() })} />
      <button class="del" onclick={remove} title="Profil löschen">🗑</button>
    </div>
    <div class="chips">
      {#each p.exes as exe}
        <span class="chip">{exe}<button onclick={() => save({ ...p, exes: p.exes.filter((x) => x !== exe) })} title="Entfernen">✕</button></span>
      {/each}
      {#if s?.last_exe && !p.exes.includes(s.last_exe)}
        <button class="add" onclick={() => addExe(s.last_exe ?? "")} title="Zuletzt benutztes Programm">+ {s.last_exe}</button>
      {/if}
      <input class="exe" type="text" placeholder="programm.exe" bind:value={newExe} onkeydown={(e) => e.key === "Enter" && addExe(newExe)} onchange={() => addExe(newExe)} />
    </div>
    <p class="hint">Gilt, solange eines dieser Programme im Vordergrund ist{s?.active_profile === p.id ? " – gerade aktiv ●" : ""}. Beleuchtung und OLED-Bilder bleiben wie im Standard.</p>
  {/if}
</section>
{#if !v8 && s?.connection === "connected"}
  <p class="hint">Profile je Programm, Ebene 2, Halten/Doppelt und Makros brauchen Firmware 0.11 – unter ⚙ Einstellungen aktualisieren.</p>
{/if}

<style>
  .bar { display: flex; flex-direction: column; gap: 8px; }
  .bar[inert] { opacity: 0.45; }
  .row { display: flex; gap: 6px; align-items: center; }
  .row select, .row input { flex: 1; min-width: 0; }
  .row button { padding: 5px 10px; font-size: 12px; }
  .layers { display: flex; gap: 2px; }
  .layers button { padding: 5px 8px; font-size: 12px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chip { display: inline-flex; align-items: center; gap: 4px; padding: 2px 4px 2px 10px; border-radius: 999px; background: var(--surface-2); font-size: 12px; }
  .chip button { padding: 0 6px; font-size: 11px; border: none; background: none; }
  .add { padding: 3px 10px; font-size: 12px; border-radius: 999px; }
  .exe { width: 120px; font-size: 12px; padding: 3px 8px; }
  .hint { margin: 0; }
</style>
