<script lang="ts">
  // Welche Belegung bearbeitet wird: Standard (gespeichert im Board) oder ein Programm-Profil.
  // part "top" = Auswahl in der Kopfzeile, "row" = Zeile darunter (Programme, Name, Löschen) bei eigenem Profil.
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { addProfile, appState, current, editProfile, lastError, view, type Profile } from "$lib/store";
  import Icon from "./Icon.svelte";

  let { part }: { part: "top" | "row" } = $props();
  const s = $derived($appState);
  const v8 = $derived((s?.proto ?? 0) >= 8);
  const profiles = $derived(s?.profiles ?? []);
  const p = $derived($current.profile);
  const activeName = $derived(profiles.find((x) => x.id === s?.active_profile)?.name ?? "Standard");
  // Warum gerade dieses Profil gilt: das zuletzt aktive Programm (MacroBoard selbst zählt nicht)
  const why = $derived(
    s?.profile_pin != null ? "fest eingestellt" : s?.active_profile ? `${s.last_exe ?? "Programm"} im Vordergrund` : s?.last_exe ? `kein Profil für ${s.last_exe}` : "kein Programm-Profil aktiv",
  );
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

{#if part === "top"}
  <select class="select prof" value={$view.profile ?? ""} disabled={!v8} aria-label="Profil wählen"
    onchange={(e) => pick(e.currentTarget.value)} title="Welche Belegung du bearbeitest">
    <option value="">Standard{s?.active_profile ? "" : " ●"}</option>
    {#each profiles as x}<option value={x.id}>{x.name}{s?.active_profile === x.id ? " ●" : ""}</option>{/each}
  </select>
  <button class="btn btn-sm" disabled={!v8} onclick={create} title="Neues Profil (Kopie der Standard-Belegung)"><Icon name="plus" />Profil</button>
  {#if v8}<span class="why"><span class="act"><i></i></span>am Board: <b>{activeName}</b> · {why}</span>
    {#if s?.profile_pin != null}
      <button class="btn btn-sm btn-ghost" title="Wieder je Programm im Vordergrund wählen" onclick={() => invoke("set_profile_pin", { pin: null })}>Automatisch</button>
    {/if}
  {/if}
{:else if !v8 && s?.connection === "connected"}
  <div class="profrow"><Icon name="info" />Profile je Programm, Ebene 2, Halten/Doppelt und Makros brauchen Firmware 0.11 – unter Optionen aktualisieren.</div>
{:else if p}
  <div class="profrow">
    <span>Aktiv bei</span>
    <div class="chips">
      {#each p.exes as exe}
        <span class="chip">{exe}<button aria-label="{exe} entfernen" onclick={() => save({ ...p, exes: p.exes.filter((x) => x !== exe) })}><Icon name="x" /></button></span>
      {/each}
      {#if s?.last_exe && !p.exes.includes(s.last_exe)}
        <button class="chip chip-add" onclick={() => addExe(s.last_exe ?? "")} title="Zuletzt benutztes Programm"><Icon name="plus" />{s.last_exe}</button>
      {/if}
      <input class="input exe" placeholder="programm.exe" aria-label="Programm hinzufügen" bind:value={newExe}
        onkeydown={(e) => e.key === "Enter" && addExe(newExe)} onchange={() => addExe(newExe)} />
    </div>
    <div class="row" style="margin-left:auto">
      <label class="sr" for="pname">Profilname</label>
      <input id="pname" class="input" style="height:30px;width:160px;flex:none" value={p.name}
        onchange={(e) => e.currentTarget.value.trim() && save({ ...p, name: e.currentTarget.value.trim() })} />
      <button class="btn btn-sm btn-icon btn-danger" aria-label="Profil löschen" title="Profil löschen" onclick={remove}><Icon name="trash" /></button>
    </div>
  </div>
{/if}

<style>
  .prof { width: 220px; height: 30px; }
  .exe { height: 26px; width: 130px; flex: none; font-size: 12px; }
</style>
