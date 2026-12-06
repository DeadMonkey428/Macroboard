<script lang="ts">
  import "../theme.css";
  import "$lib/theme";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { appState, canUndo, init, keyLayout, lastError, oledEditor, setSlot, setSlotAction, snack, undo } from "$lib/store";
  import { keyAt } from "$lib/hit";
  import { syncOled } from "$lib/oledSync";
  import BoardView from "$lib/components/BoardView.svelte";
  import Inspector from "$lib/components/Inspector.svelte";
  import ProfileBar from "$lib/components/ProfileBar.svelte";
  import StatusPill from "$lib/components/StatusPill.svelte";
  import BoardPanel from "$lib/components/BoardPanel.svelte";
  import OledEditor from "$lib/components/OledEditor.svelte";
  import TestMode from "$lib/components/TestMode.svelte";
  import Soundboard from "$lib/components/Soundboard.svelte";
  import LedPatternEditor from "$lib/components/LedPatternEditor.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Setup from "$lib/components/Setup.svelte";

  let selected = $state(0);
  let page: "board" | "patterns" | "settings" | "sounds" = $state("board");
  let openLightAfterPattern = $state(false);
  let dropKey: number | null = $state(null);
  let keyEls: HTMLElement[] = $state([]);
  const AUDIO = /\.(mp3|wav|ogg|flac)$/i;
  const TITLES = { board: "Board", patterns: "Muster", sounds: "Sounds", settings: "Optionen" };
  const connected = $derived($appState?.connection === "connected");
  function addPatternToEffects() {
    page = "board";
    openLightAfterPattern = true;
  }
  // Einrichtungs-Assistent: erst nach ein paar Sekunden ohne Board (beim Start findet die App es meist sofort)
  let setupSkipped = $state(false);
  let searchingLong = $state(false);
  $effect(() => {
    if ($appState?.connection !== "searching") return void (searchingLong = false);
    const t = setTimeout(() => (searchingLong = true), 2500);
    return () => clearTimeout(t);
  });

  onMount(() => {
    init();
    // Ziehen & Ablegen aus dem Explorer: Datei/Programm/Ordner auf eine Taste → Applikation
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "leave") return void (dropKey = null);
      // Sounds-Seite: alle abgelegten Audiodateien in die Bibliothek
      if (page === "sounds") {
        const audio = p.type === "drop" ? p.paths.filter((x) => AUDIO.test(x)) : [];
        if (audio.length) invoke("add_sounds", { paths: audio }).catch((e) => lastError.set(String(e)));
        return;
      }
      if (page !== "board") return;
      const scale = window.devicePixelRatio || 1;
      const key = "position" in p ? keyAt(keyEls.map((el) => el.getBoundingClientRect()), p.position.x / scale, p.position.y / scale) : null;
      if (p.type === "over" || p.type === "enter") dropKey = key;
      if (p.type === "drop") {
        dropKey = null;
        const path = p.paths[0];
        if (key === null || !path || !$appState?.config) return;
        const name = path.split(/[\\/]/).filter(Boolean).pop()?.replace(/\.[^.]+$/, "") ?? path;
        selected = key;
        // Audiodatei → in die Sound-Bibliothek und der Taste zuweisen
        if (AUDIO.test(path)) {
          invoke<string[]>("add_sounds", { paths: [path] }).then(([id]) => {
            if (!id) return;
            setSlot(key, { type: "host" });
            setSlotAction(key, { kind: "sound", target: id, args: "", label: name });
          }, (e) => lastError.set(String(e)));
          return;
        }
        setSlot(key, { type: "host" });
        setSlotAction(key, { kind: "open", target: path, args: "", label: name });
      }
    });
    return () => void unlisten.then((f) => f());
  });

  // OLED-Bilder neu erzeugen, wenn sich ein Tastengesicht ändert (Rust schickt sie ans Board)
  $effect(() => {
    syncOled($appState, $keyLayout);
  });
</script>

<!-- Browser-Menü (Zurück, Drucken, Untersuchen …) gehört nicht in eine App; in Eingabefeldern bleibt es fürs Kopieren -->
<svelte:window oncontextmenu={(e) => { if (!(e.target as HTMLElement).closest?.("input, textarea")) e.preventDefault(); }} />

<div class="app">
  <nav class="rail" aria-label="Bereiche">
    <div class="logo-mark" title="MacroBoard" aria-label="MacroBoard" role="img">
      {#each [0, 0, 1, 0, 1, 0, 1, 0, 0] as on}<i class:on={on === 1}></i>{/each}
    </div>
    <button class="rail-btn" class:is-on={page === "board"} onclick={() => (page = "board")}><Icon name="grid" />Board</button>
    <button class="rail-btn" class:is-on={page === "patterns"} onclick={() => (page = "patterns")}><Icon name="palette" />Muster</button>
    <button class="rail-btn" class:is-on={page === "sounds"} onclick={() => (page = "sounds")}><Icon name="music" />Sounds</button>
    <button class="rail-btn" class:is-on={page === "settings"} onclick={() => (page = "settings")}><Icon name="gear" />Optionen</button>
    <span class="rail-sp"></span>
    <TestMode part="toggle" onopen={() => (page = "board")} />
    <span class="rail-status" class:is-bad={!connected} title={connected ? `Verbunden · ${$appState?.port}` : "Kein Board"}></span>
  </nav>

  <div class="col">
    <header class="topbar">
      <h1 class="title">{TITLES[page]}</h1>
      {#if page === "board" && $appState?.config}<ProfileBar part="top" />{/if}
      <div class="top-right">
        {#if page === "board"}
          <button class="btn btn-sm btn-icon btn-ghost" disabled={!$canUndo} onclick={undo} aria-label="Rückgängig" title="Rückgängig (Strg+Z)"><Icon name="undo" /></button>
        {/if}
        <StatusPill />
      </div>
    </header>
    {#if page === "board" && $appState?.config}<ProfileBar part="row" />{/if}

    {#if $appState?.update_mode}
      <div class="banner" role="status">
        <Icon name="upload" />
        <span><b>Update-Modus</b> – Taste 1 war beim Einstecken gedrückt. Das Laufwerk CIRCUITPY ist für Windows
          beschreibbar, OLED-Icons werden nur angezeigt, nicht gespeichert. Für den Normalbetrieb Board ab- und
          wieder anstecken (ohne Taste 1).</span>
      </div>
    {/if}

    {#if page === "settings"}
      <div class="page-wrap"><BoardPanel /></div>
    {:else if page === "patterns"}
      <div class="page-wrap"><LedPatternEditor onadd={addPatternToEffects} /></div>
    {:else if page === "sounds"}
      <div class="page-wrap"><Soundboard /></div>
    {:else}
      <div class="main">
        <div class="stage" class:is-offline={!connected} class:is-asleep={connected && $appState?.asleep}>
          <BoardView bind:selected bind:keyEls {dropKey} />
          {#if searchingLong && !setupSkipped}
            <Setup onfirmware={() => (page = "settings")} onskip={() => (setupSkipped = true)} />
          {/if}
          {#if connected && $appState?.asleep}
            <div class="sleep-note" role="status"><Icon name="moon" />Board schläft – PC gesperrt oder unbenutzt. LEDs und Displays sind aus.</div>
          {/if}
          {#if !connected}
            <div class="offline-note" role="status">
              <Icon name="warn" />
              {$appState?.connection === "too_old"
                ? "Firmware zu alt – unter Optionen aktualisieren."
                : $appState?.connection === "lost"
                  ? "Verbindung verloren – MacroBoard sucht weiter. Kabel prüfen oder neu suchen."
                  : "Kein Board gefunden – einstecken oder oben „Neu suchen“."}
            </div>
          {/if}
        </div>
        <aside class="side" aria-label="Editor">
          {#if $appState?.test_mode}
            <TestMode part="panel" />
          {:else if $appState?.config}
            <Inspector index={selected} onselect={(i) => (selected = i)} onopensounds={() => (page = "sounds")}
              openLight={openLightAfterPattern} onLightOpened={() => (openLightAfterPattern = false)} />
          {:else}
            <p class="hint empty-side">Sobald das Board verbunden ist, kannst du hier Tasten und Beleuchtung einstellen.</p>
          {/if}
        </aside>
      </div>
    {/if}

    {#if $snack}
      <div class="snack" role="status">
        <span>{$snack}</span>
        {#if $canUndo}<button onclick={undo}><Icon name="undo" />Rückgängig</button>{/if}
      </div>
    {/if}

    {#if $lastError || $appState?.last_error}
      <div class="toast" role="alert">
        <Icon name="warn" />
        <span>{$lastError || $appState?.last_error}</span>
        <button class="btn btn-sm btn-icon btn-ghost" aria-label="Meldung schließen"
          onclick={() => { lastError.set(null); invoke("clear_error"); }}><Icon name="x" /></button>
      </div>
    {/if}
  </div>

  {#if $oledEditor !== null}
    <OledEditor index={$oledEditor} onclose={() => oledEditor.set(null)} />
  {/if}
</div>

<style>
  .empty-side { padding: 20px; }
</style>
