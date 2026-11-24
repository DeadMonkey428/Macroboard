<script lang="ts">
  // Rechte Spalte im Editor: Art der Aktion für die gewählte Geste + ihr Editor + Display der Taste.
  import { open } from "@tauri-apps/plugin-dialog";
  import { invoke } from "@tauri-apps/api/core";
  import { appState, current, keyLayout, lastError, oledEditor, setSlot, setSlotAction, view, type Action, type LiveWidget, type PlainEntry, type Step } from "$lib/store";
  import { CONSUMER, HID_NAMES, comboLabel, fits } from "$lib/keys";
  import { SYSTEM, keyGlyph, toggleOn } from "$lib/labels";
  import { slotId } from "$lib/keymap";
  import { Recorder } from "$lib/recorder";
  import { APPS, activeApp, isAppEntry, isMacroKey, isMicKey, isSoundKey, type App } from "$lib/apps";
  import SoundLibrary from "./SoundLibrary.svelte";
  import MacroEditor from "./MacroEditor.svelte";
  import ProgramList from "./ProgramList.svelte";
  import Icon from "./Icon.svelte";

  let { index, onopensounds }: { index: number; onopensounds?: () => void } = $props();

  const MODS: [number, string][] = [
    [224, "Strg L"], [228, "Strg R"], [225, "Shift L"], [229, "Shift R"],
    [226, "Alt"], [230, "AltGr"], [227, "Win L"], [231, "Win R"],
  ];
  const KEY_LIST = Object.entries(HID_NAMES)
    .map(([c, n]) => [Number(c), n] as [number, string])
    .filter(([c]) => c < 224)
    .sort((a, b) => a[0] - b[0]);
  const GEST_NAME = { tap: "Tippen", hold: "Halten", double: "Doppelt" };

  const entry: PlainEntry = $derived($current.entry(index));
  const action: Action | undefined = $derived($current.action(index));
  const codes: number[] = $derived(entry.type === "combo" ? entry.codes : []);
  const v8 = $derived(($appState?.proto ?? 0) >= 8);
  const LIVE: [LiveWidget | "", string][] = [["", "Bild"], ["clock", "Uhr"], ["cpu", "CPU"], ["volume", "Lautstärke"], ["song", "Song"]];
  const live = $derived($appState?.oled_live?.[String(index)] ?? "");
  function setLive(w: string) {
    invoke("set_oled_live", { key: index, widget: w || null }).catch((e) => lastError.set(String(e)));
  }

  function setEntry(e: PlainEntry) {
    setSlot(index, e);
  }
  function setAction(_i: number, a: Action | null) {
    setSlotAction(index, a);
  }
  function setCodes(next: number[]) {
    setEntry(next.length ? { type: "combo", codes: next } : { type: "none" });
  }
  function toggleMod(m: number) {
    if (codes.includes(m)) setCodes(codes.filter((c) => c !== m));
    else if (fits(codes, m)) setCodes([m, ...codes]);
  }
  // Auswahl fügt die Taste sofort hinzu
  function addKey(e: Event) {
    const sel = e.currentTarget as HTMLSelectElement;
    const pick = Number(sel.value);
    sel.value = "";
    if (pick && fits(codes, pick)) setCodes([...codes, pick]);
  }
  /** "Strg+Shift++" → ["Strg", "Shift", "+"] */
  const chips = (label: string) => label.split(/\+(?=.)/);

  // --- Aufnehmen über die physische Tastenposition (Logik in recorder.ts, getestet) ---
  let recording = $state(false);
  let rec: number[] = $state([]);
  let recIndex = 0; // Taste, für die gerade aufgenommen wird (gesetzt in startRecording)
  const recorder = new Recorder((codes) => setSlot(recIndex, { type: "combo", codes }));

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
    $view; // … ebenso anderes Profil, andere Ebene oder Geste
    return cancelRecording;
  });

  // Reiter „Sounds“/„Makro“ angeklickt, aber noch nichts gewählt (Taste bleibt bis zur Wahl unverändert)
  let soundTab = $state(false);
  let macroTab = $state(false);
  $effect(() => {
    index;
    $view;
    soundTab = false;
    macroTab = false;
  });
  const sound = $derived(!macroTab && (isSoundKey(entry, action) || soundTab));
  const macro = $derived(!soundTab && (isMacroKey(entry, action) || macroTab));
  const other = $derived(!recording && !sound && !macro);
  function choose(e: PlainEntry) {
    cancelRecording();
    soundTab = false;
    macroTab = false;
    // nur „Programm öffnen“ gehört zum Reiter Programme – jede andere Host-Aktion käme sonst mit „host“ zurück
    if (action && action.kind !== "open") setAction(index, null);
    setEntry(e);
  }
  /** Text / Webseite / System: Aktion sofort anlegen, Inhalt im Editor darunter. */
  type HostKind = "text" | "web" | "system" | "toggle";
  const kind = $derived(entry.type === "host" ? action?.kind : undefined);
  function pickKind(k: HostKind) {
    cancelRecording();
    soundTab = false;
    macroTab = false;
    if (kind === k) return;
    if (entry.type !== "host") setEntry({ type: "host" });
    if (k === "toggle") return setAction(index, { kind: k, target: "mic", args: "", label: "", states: structuredClone(TOGGLE_DEFAULT) });
    setAction(index, { kind: k, target: "", args: k === "web" ? "tab" : "", label: "" });
  }

  // --- Umschalt-Taste ---
  const TOGGLE_DEFAULT = [{ label: "Mikro an", color: [34, 197, 94] as [number, number, number] }, { label: "Stumm", color: [239, 68, 68] as [number, number, number] }];
  const SWATCHES = ["#22c55e", "#ef4444", "#f59e0b", "#3b82f6", "#a855f7", "#ec4899", "#ffffff"];
  const hex = (c: number[]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
  const slot = $derived(slotId(index, $current.layer, $current.gesture));
  const togNow = $derived($appState ? toggleOn($appState, slot, action) : null);
  function saveToggle(change: Partial<Action>) {
    if (entry.type !== "host") setEntry({ type: "host" });
    const base = action?.kind === "toggle" ? action : { kind: "toggle" as const, target: "mic", args: "", label: "", states: structuredClone(TOGGLE_DEFAULT) };
    setAction(index, { ...base, ...change });
  }
  function setState(z: number, change: { label?: string; color?: [number, number, number] }) {
    const states = structuredClone(action?.states ?? TOGGLE_DEFAULT);
    states[z] = { ...states[z], ...change };
    saveToggle({ states });
  }
  let togRec = $state(false);
  let togCodes: number[] = $state([]);
  const togRecorder = new Recorder((codes) => saveToggle({ steps: [{ keys: codes }] }));
  function togKey(e: KeyboardEvent) {
    if (togRecorder.key(e.type as "keydown" | "keyup", e.code, e.repeat)) {
      e.preventDefault();
      e.stopPropagation();
    }
    togCodes = togRecorder.codes;
    if (!togRecorder.active) togStop();
  }
  function togStop() {
    togRec = false;
    window.removeEventListener("keydown", togKey, true);
    window.removeEventListener("keyup", togKey, true);
  }
  function togStart() {
    togRecorder.start();
    togRec = true;
    togCodes = [];
    window.addEventListener("keydown", togKey, true);
    window.addEventListener("keyup", togKey, true);
  }
  $effect(() => {
    index;
    $view;
    return () => {
      togRecorder.cancel();
      togStop();
    };
  });
  const togKeys = $derived(action?.steps?.[0] && "keys" in action.steps[0] ? action.steps[0].keys : []);
  function saveAs(k: HostKind, change: Partial<Action> = {}) {
    if (entry.type !== "host") setEntry({ type: "host" });
    setAction(index, { kind: k, target: k === "text" ? target : target.trim(), args, label: label.trim(), ...change });
  }
  const WEB_MODES = [["tab", "Tab im Browser"], ["window", "Neues Fenster"], ["app", "App-Fenster"]];

  function setMacro(steps: Step[], label: string) {
    if (entry.type !== "host") setEntry({ type: "host" });
    setAction(index, { kind: "macro", target: "", args: "", label, steps });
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
  const MEDIA = Object.entries(CONSUMER).filter(([c]) => Number(c) !== 402); // Rechner gehört zu den Programmen
  // Ebene-2-Taste: wirkt sofort beim Drücken, hat kein Halten/Doppelt
  const layerGesture = $derived(
    $current.gesture !== "tap" && entry.type === "none" && ($current.layer ? $current.map.layer : $current.map.keys)?.[index]?.type === "layer",
  );

  const types = $derived([
    { label: "Kombination", icon: "kbd", on: recording || (other && entry.type === "combo"), show: true,
      pick: () => { soundTab = false; macroTab = false; if (entry.type !== "combo" && !recording) startRecording(); } },
    { label: "Medien", icon: "vol", on: other && ((entry.type === "consumer" && !isAppEntry(entry)) || isMicKey(entry, action)), show: true,
      pick: () => choose({ type: "consumer", code: 205 }) },
    { label: "Programme", icon: "rocket", on: other && isAppEntry(entry, action), show: true, pick: () => choose({ type: "host" }) },
    { label: "Text", icon: "text", on: other && kind === "text", show: true, pick: () => pickKind("text") },
    { label: "Webseite", icon: "globe", on: other && kind === "web", show: true, pick: () => pickKind("web") },
    { label: "System", icon: "power", on: other && kind === "system", show: true, pick: () => pickKind("system") },
    { label: "Umschalten", icon: "toggle", on: other && kind === "toggle", show: true, pick: () => pickKind("toggle") },
    { label: "Sounds", icon: "music", on: !recording && sound, show: true,
      pick: () => { cancelRecording(); macroTab = false; soundTab = true; } },
    { label: "Makro", icon: "macro", on: !recording && macro, show: v8,
      pick: () => { cancelRecording(); soundTab = false; macroTab = true; } },
    { label: "Ebene 2", icon: "layer", on: other && entry.type === "layer", show: v8 && $current.layer === 0 && $current.gesture === "tap",
      pick: () => choose({ type: "layer" }) },
    { label: "Nichts", icon: "none", on: other && entry.type === "none", show: true, pick: () => choose({ type: "none" }) },
  ].filter((t) => t.show));
</script>

<div class="dock-r">
  <div class="sec">
    <div class="sec-h">
      <span>Aktion · <em>{GEST_NAME[$current.gesture]}</em></span>
      {#if entry.type !== "none" && !recording}
        <button class="btn btn-sm btn-ghost" onclick={() => choose({ type: "none" })}><Icon name="x" />Leeren</button>
      {/if}
    </div>
    {#if layerGesture}
      <div class="card"><div class="info"><Icon name="layer" />Eine Ebene-2-Taste hat kein Halten/Doppelt – sie wirkt sofort beim Drücken.</div></div>
    {:else}
      <div class="types">
        {#each types as t}
          <button class="tile" class:is-on={t.on} aria-pressed={t.on} onclick={t.pick}><Icon name={t.icon} />{t.label}</button>
        {/each}
      </div>
    {/if}
  </div>

  {#if layerGesture}
    <!-- nichts weiter -->
  {:else if macro}
    <MacroEditor steps={action?.kind === "macro" ? (action.steps ?? []) : []} label={action?.kind === "macro" ? action.label : ""} onchange={setMacro} />
  {:else if recording || (!sound && entry.type === "combo")}
    <div class="card">
      <div class="sec-h">Kombination
        <button class="tip" aria-label="Hilfe zur Kombination" data-tip="Ins Feld klicken und die Tasten auf der PC-Tastatur drücken. Kombinationen, die Windows abfängt (Win+D, Alt+Tab) und F13–F24 unten von Hand zusammenstellen."><Icon name="info" /></button>
      </div>
      <button class="combo" class:is-rec={recording} onclick={recording ? stopRecording : startRecording}>
        {#if recording && !rec.length}
          Drücke jetzt die Kombination …
        {:else if recording || codes.length}
          {#each chips(comboLabel(recording ? rec : codes, $keyLayout)) as k, i}
            {#if i}<span class="plus">+</span>{/if}<span class="kbd">{k}</span>
          {/each}
        {:else}
          Kombination drücken
        {/if}
      </button>
      {#if recording}
        <div class="row">
          <button class="btn btn-sm btn-primary" onclick={stopRecording}><Icon name="check" />Übernehmen</button>
          <button class="btn btn-sm" onclick={cancelRecording}>Abbrechen</button>
        </div>
        <p class="hint">Bei Win-Kombinationen fängt Windows das Loslassen manchmal ab – dann „Übernehmen“.</p>
      {/if}
      <div class="grid-4">
        {#each MODS as [m, name]}
          <button class="btn btn-sm" class:is-on={codes.includes(m)} style="justify-content:center" aria-pressed={codes.includes(m)} onclick={() => toggleMod(m)}>{name}</button>
        {/each}
      </div>
      <div class="row">
        <select class="select" style="flex:1" onchange={addKey} value="" aria-label="Taste hinzufügen">
          <option value="" disabled>+ Taste hinzufügen …</option>
          {#each KEY_LIST as [c, n]}<option value={c}>{n}</option>{/each}
        </select>
        <button class="btn btn-sm btn-ghost" onclick={() => setCodes([])}>Leeren</button>
      </div>
    </div>
  {:else if sound}
    <SoundLibrary selected={isSoundKey(entry, action) ? action?.target : undefined} onopen={onopensounds}
      onpick={(s) => { setEntry({ type: "host" }); setAction(index, { kind: "sound", target: s.id, args: "", label: s.name }); soundTab = false; }} />
  {:else if kind === "text"}
    <div class="card">
      <div class="sec-h">Text tippen
        <button class="tip" aria-label="Hilfe zu Text" data-tip="Wird an der Cursor-Position getippt – jedes Tastaturlayout, auch Umlaute und Emoji. Zeilenumbruch = Enter."><Icon name="info" /></button>
      </div>
      <textarea class="input" aria-label="Text" placeholder="Viele Grüße …" bind:value={target} onchange={() => saveAs("text")}></textarea>
      <div class="row wrap" style="gap:16px">
        <label class="check"><input type="checkbox" checked={args === "enter"} onchange={(e) => saveAs("text", { args: e.currentTarget.checked ? "enter" : "" })} />Danach Enter</label>
        <input class="input" aria-label="Anzeigename" placeholder="Anzeigename (optional)" bind:value={label} onchange={() => saveAs("text")} />
      </div>
    </div>
  {:else if kind === "web"}
    <div class="card">
      <div class="row">
        <label class="sr" for="wurl">Webadresse</label>
        <input id="wurl" class="input" placeholder="https://…" bind:value={target} onchange={() => saveAs("web")} />
      </div>
      <div class="row wrap">
        <span class="ctx-sub">Öffnen als</span>
        <div class="seg" role="group" aria-label="Öffnen als">
          {#each WEB_MODES as [m, name]}
            <button class:is-on={(args || "tab") === m} aria-pressed={(args || "tab") === m} onclick={() => saveAs("web", { args: m })}>{name}</button>
          {/each}
        </div>
        <button class="tip" aria-label="Hilfe zu Webseite" data-tip="Tab: im Standardbrowser. Neues Fenster und App-Fenster (ohne Leisten) öffnen Microsoft Edge."><Icon name="info" /></button>
      </div>
      <input class="input" style="flex:none" aria-label="Anzeigename" placeholder="Anzeigename (optional)" bind:value={label} onchange={() => saveAs("web")} />
    </div>
  {:else if kind === "system"}
    <div class="grid-4">
      {#each SYSTEM as [id, name, glyph]}
        <button class="tile" class:is-on={action?.target === id} aria-pressed={action?.target === id} onclick={() => saveAs("system", { target: id, label: "" })}><Icon name={glyph} />{name}</button>
      {/each}
    </div>
    {#if !action?.target}<div class="info"><Icon name="info" />Wähle, was die Taste am PC tun soll.</div>{/if}
  {:else if kind === "toggle"}
    {@const states = action?.states ?? TOGGLE_DEFAULT}
    <div class="card">
      <div class="sec-h">Schaltet
        <button class="tip" aria-label="Hilfe zu Umschalten" data-tip="Jeder Druck wechselt zwischen A und B. LED und Display zeigen den Zustand. Beim Mikrofon ist es der echte Windows-Zustand – auch wenn du in Discord oder Windows selbst klickst."><Icon name="info" /></button>
      </div>
      <div class="seg" role="group" aria-label="Was wird umgeschaltet" style="align-self:flex-start">
        <button class:is-on={action?.target === "mic"} aria-pressed={action?.target === "mic"} onclick={() => saveToggle({ target: "mic", steps: [] })}>Mikrofon</button>
        <button class:is-on={action?.target !== "mic"} aria-pressed={action?.target !== "mic"} disabled={!v8} title={v8 ? "" : "Ab Firmware 0.11"}
          onclick={() => saveToggle({ target: "keys" })}>Tasten-Kombination</button>
      </div>
      {#if action?.target !== "mic"}
        <button class="combo" class:is-rec={togRec} onclick={togRec ? () => { togRecorder.stop(); togStop(); } : togStart}>
          {#if togRec}
            {togCodes.length ? comboLabel(togCodes, $keyLayout) : "Drücke jetzt die Kombination …"}
          {:else if togKeys.length}
            {#each chips(comboLabel(togKeys, $keyLayout)) as k, i}{#if i}<span class="plus">+</span>{/if}<span class="kbd">{k}</span>{/each}
          {:else}
            Kombination drücken, z. B. Strg+Shift+M für Discord stumm
          {/if}
        </button>
      {/if}
      <div class="tog-grid">
        {#each states as st, z}
          {@const now = togNow === (z === 1)}
          <div class="tog-state" class:is-on={now}>
            <div class="tog-h"><i style="background: {hex(st.color)}"></i>{z ? "Zustand B" : "Zustand A"}
              {#if now}<span class="act" style="margin-left:auto"><i></i>jetzt</span>{/if}</div>
            <input class="input" style="flex:none" aria-label="Beschriftung {z ? 'B' : 'A'}" value={st.label} onchange={(e) => setState(z, { label: e.currentTarget.value })} />
            <div class="swatches">
              {#each SWATCHES as h}
                <button class="sw sw-sm" class:is-on={hex(st.color) === h} style="background: {h}" aria-label="Farbe {h}" onclick={() => setState(z, { color: rgb(h) })}></button>
              {/each}
              <input type="color" aria-label="Eigene Farbe {z ? 'B' : 'A'}" value={hex(st.color)} oninput={(e) => setState(z, { color: rgb(e.currentTarget.value) })} />
            </div>
          </div>
        {/each}
      </div>
      {#if action?.target !== "mic"}
        <div class="row">
          <button class="btn btn-sm" onclick={() => invoke("flip_toggle", { slot })}><Icon name="toggle" />Zustand wechseln</button>
          <span class="ctx-sub">Wenn Board und Programm nicht mehr zusammenpassen.</span>
        </div>
      {/if}
      {#if $current.gesture !== "tap"}<div class="info"><Icon name="info" />LED und Display zeigen den Zustand nur bei „Tippen“.</div>{/if}
    </div>
  {:else if isAppEntry(entry, action)}
    <div class="card">
      <div class="grid-4">
        {#each APPS as a}
          <button class="tile tile-row" class:is-on={app === a} aria-pressed={app === a} onclick={() => pickApp(a)}><span>{a.icon}</span>{a.name}</button>
        {/each}
      </div>
      <ProgramList selected={action?.target} onpick={(p) => { target = p.path; args = ""; label = p.name; saveAction(); }} />
      <div class="row">
        <label class="sr" for="apath">Eigene Datei, Ordner oder Webadresse</label>
        <input id="apath" class="input" placeholder="Datei, Ordner oder https://…" bind:value={target} onchange={saveAction} />
        <button class="btn" onclick={browse}><Icon name="folder" />Durchsuchen …</button>
      </div>
      <div class="row">
        <input class="input" aria-label="Startparameter" placeholder="Startparameter (optional)" bind:value={args} onchange={saveAction} />
        <input class="input" aria-label="Anzeigename" placeholder="Anzeigename (optional)" bind:value={label} onchange={saveAction} />
      </div>
      <div class="info"><Icon name="info" />Startet am PC, solange MacroBoard im Tray läuft. Auch per Ziehen aufs Board.</div>
    </div>
  {:else if entry.type === "layer"}
    <div class="card"><div class="info"><Icon name="layer" />Solange diese Taste gehalten wird, gilt Ebene 2 (über dem Board umschalten zum Belegen). Leere Tasten auf Ebene 2 tun dasselbe wie auf Ebene 1.</div></div>
  {:else if entry.type === "consumer" || isMicKey(entry, action)}
    <div class="grid-4">
      {#each MEDIA as [c, n]}
        {@const on = entry.type === "consumer" && entry.code === Number(c)}
        <button class="tile" class:is-on={on} aria-pressed={on} onclick={() => choose({ type: "consumer", code: Number(c) })}>
          <Icon name={keyGlyph({ type: "consumer", code: Number(c) })} />{n}
        </button>
      {/each}
      <button class="tile" class:is-on={isMicKey(entry, action)} aria-pressed={isMicKey(entry, action)} title="Windows-Mikro stumm/an – Taste leuchtet rot, solange stumm"
        onclick={() => { setEntry({ type: "host" }); setAction(index, { kind: "mic", target: "", args: "", label: "" }); }}><Icon name="micoff" />Mikro stumm</button>
    </div>
    <div class="info"><Icon name="info" />Lauter und Leiser wiederholen sich beim Halten. „Stumm“ und „Mikro stumm“ leuchten rot, solange stumm.</div>
  {:else}
    <div class="info"><Icon name="none" />Diese {$current.gesture === "tap" ? "Taste" : "Geste"} tut nichts.</div>
  {/if}

  {#if $appState?.displays.includes(index) && !$current.profile}
    <div class="sec">
      <div class="sec-h">Display
        <button class="tip" aria-label="Hilfe zum Display" data-tip="OLED 72 × 40 Pixel, einfarbig. Uhr, CPU, Lautstärke und Song aktualisieren sich live. Das Display gehört zur Standard-Belegung."><Icon name="info" /></button>
      </div>
      {#if v8}
        <div class="seg seg-full" role="group" aria-label="Display zeigt">
          {#each LIVE as [w, name]}
            <button class:is-on={live === w} aria-pressed={live === w} style="padding:0 6px" onclick={() => setLive(w)}>{name}</button>
          {/each}
        </div>
      {/if}
      {#if !live}<button class="btn" style="align-self:flex-start" onclick={() => oledEditor.set(index)}><Icon name="image" />OLED bearbeiten</button>{/if}
    </div>
  {/if}
</div>
