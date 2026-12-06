<script lang="ts">
  // Welche Belegung bearbeitet wird: Standard (gespeichert im Board) oder ein Programm-Profil.
  // part "top" = Auswahl in der Kopfzeile, "row" = Zeile darunter (Programme, Name, Löschen) bei eigenem Profil.
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { addProfile, appState, current, editProfile, lastError, view, type Profile } from "$lib/store";
  import Icon from "./Icon.svelte";
  import ProgramList, { type Program } from "./ProgramList.svelte";

  let { part }: { part: "top" | "row" } = $props();
  const s = $derived($appState);
  const v8 = $derived((s?.proto ?? 0) >= 8);
  const profiles = $derived(s?.profiles ?? []);
  const p = $derived($current.profile);
  const selectedProfileName = $derived(profiles.find((x) => x.id === $view.profile)?.name ?? "Standard");
  let profileDropdown = $state<HTMLDetailsElement | null>(null);
  const activeName = $derived(profiles.find((x) => x.id === s?.active_profile)?.name ?? "Standard");
  // Warum gerade dieses Profil gilt: das zuletzt aktive Programm (MacroBoard selbst zählt nicht)
  const why = $derived(
    s?.profile_pin != null ? "fest eingestellt" : s?.active_profile ? `${s.last_exe ?? "Programm"} im Vordergrund` : s?.last_exe ? `kein Profil für ${s.last_exe}` : "kein Programm-Profil aktiv",
  );
  let showApps = $state(false);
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
  function closeProfileDropdown() {
    if (profileDropdown) profileDropdown.open = false;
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
  async function remove(id: string) {
    const target = profiles.find((x) => x.id === id);
    if (!target) return;
    const ok = await ask(`Profil „${target.name}“ löschen?`, { title: "Profil löschen", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" });
    if (!ok) return;
    try {
      await invoke("delete_profile", { id });
      if ($view.profile === id) pick("");
    } catch (e) { lastError.set(String(e)); }
  }
  function addExe(exe: string) {
    const e = exe.trim().toLowerCase();
    if (p && e && !p.exes.includes(e)) save({ ...p, exes: [...p.exes, e] });
    newExe = "";
  }
  function chooseApp(program: Program) {
    // Desktop-Apps ohne App-ID: Pfad endet auf die .exe. Sonst (Store-App, App-ID) nur der Anzeigename –
    // stimmt der nicht mit dem Prozess überein, hilft das Eingabefeld oder der Chip „zuletzt benutzt“.
    const file = program.path.split("\\").pop() ?? "";
    addExe(/\.exe$/i.test(file) ? file : program.name);
    showApps = false;
  }
</script>

{#if part === "top"}
  <details class="profile-dropdown" bind:this={profileDropdown}>
    <summary class="select prof" aria-label="Profil wählen" title="Profil wählen">
      <span>{selectedProfileName}</span><Icon name="chev" />
    </summary>
    <div class="profile-options">
      <button class="profile-choice" class:is-selected={!$view.profile} onclick={() => { pick(""); closeProfileDropdown(); }}>
        <span>Standard</span>{#if !s?.active_profile}<span class="profile-dot" title="Am Board aktiv"></span>{/if}
      </button>
      {#each profiles as x (x.id)}
        <div class="profile-option">
          <button class="profile-choice" class:is-selected={$view.profile === x.id} onclick={() => { pick(x.id); closeProfileDropdown(); }}>
            <span>{x.name}</span>{#if s?.active_profile === x.id}<span class="profile-dot" title="Am Board aktiv"></span>{/if}
          </button>
          <button class="btn btn-sm btn-icon btn-danger profile-delete" aria-label="Profil {x.name} löschen" title="Profil {x.name} löschen" onclick={() => remove(x.id)}><Icon name="trash" /></button>
        </div>
      {/each}
    </div>
  </details>
  {#if p}
    <button class="btn btn-sm btn-danger profile-delete-current" aria-label="Profil {p.name} löschen" title="Ausgewähltes Profil „{p.name}“ löschen" onclick={() => remove(p.id)}><Icon name="trash" />Löschen</button>
  {/if}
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
      <button class="btn btn-sm" onclick={() => (showApps = !showApps)} title="App aus der Programmliste auswählen"><Icon name="plus" />App auswählen</button>
      <input class="input exe" placeholder="programm.exe" aria-label="Programm von Hand hinzufügen" bind:value={newExe}
        onkeydown={(e) => e.key === "Enter" && addExe(newExe)} onchange={() => addExe(newExe)} />
    </div>
    {#if showApps}
      <div class="app-picker">
        <div class="app-picker-head"><span>Apps auf diesem Computer</span><button class="btn btn-sm btn-icon btn-ghost" aria-label="App-Auswahl einklappen" title="App-Auswahl einklappen" onclick={() => (showApps = false)}><Icon name="minus" /></button></div>
        <ProgramList onpick={chooseApp} />
      </div>
    {/if}
    <div class="row" style="margin-left:auto">
      <label class="sr" for="pname">Profilname</label>
      <input id="pname" class="input" style="height:30px;width:160px;flex:none" value={p.name}
        onchange={(e) => e.currentTarget.value.trim() && save({ ...p, name: e.currentTarget.value.trim() })} />
    </div>
  </div>
{/if}

<style>
  .profile-dropdown { position: relative; }
  .exe { height: 26px; width: 130px; flex: none; font-size: 12px; }
  .prof { width: 220px; height: 30px; display:flex; align-items:center; justify-content:center; position:relative; cursor:pointer; list-style:none; }
  .prof > span { min-width:0; overflow:hidden; padding:0 22px; text-align:center; text-overflow:ellipsis; white-space:nowrap; }
  .prof > :global(.ico) { position:absolute; top:50%; right:8px; flex:none; transform:translateY(-50%); }
  .prof::-webkit-details-marker { display:none; }
  .profile-options { position:absolute; top:calc(100% + 5px); left:0; width:260px; max-height:320px; overflow:auto; padding:5px; z-index:50; border:1px solid var(--border); border-radius:var(--radius-sm); background:var(--panel); box-shadow:0 8px 24px #0007; }
  .profile-option { display:flex; align-items:center; gap:4px; }
  .profile-choice { min-width:0; flex:1; height:32px; display:flex; align-items:center; justify-content:space-between; gap:8px; padding:0 10px; border:0; border-radius:var(--radius-sm); background:transparent; color:var(--text); text-align:left; font:inherit; cursor:pointer; }
  .profile-choice:hover,.profile-choice.is-selected { background:var(--surface-2); }
  .profile-dot { width:7px; height:7px; flex:none; border-radius:50%; background:var(--ok); }
  .profile-delete { color:var(--text-dim); }
  .profile-delete:hover { color:var(--bad); border-color:var(--bad); }
  .profile-delete-current { color:var(--bad); border-color:color-mix(in srgb,var(--bad) 55%,var(--border)); }
  .app-picker { flex-basis: 100%; max-width: 360px; margin-left: 68px; padding: 10px; border: 1px solid var(--border); border-radius: 10px; background: var(--surface); }
  .app-picker-head { display:flex; align-items:center; justify-content:space-between; margin-bottom:8px; color:var(--text-dim); }
</style>
