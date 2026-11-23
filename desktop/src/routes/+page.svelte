<script lang="ts">
  import "../theme.css";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { appState, init, keyLayout, lastError, oledEditor, setSlot, setSlotAction } from "$lib/store";
  import { keyAt } from "$lib/hit";
  import { syncOled } from "$lib/oledSync";
  import BoardView from "$lib/components/BoardView.svelte";
  import KeyEditor from "$lib/components/KeyEditor.svelte";
  import ProfileBar from "$lib/components/ProfileBar.svelte";
  import LedPanel from "$lib/components/LedPanel.svelte";
  import StatusPill from "$lib/components/StatusPill.svelte";
  import BoardPanel from "$lib/components/BoardPanel.svelte";
  import OledEditor from "$lib/components/OledEditor.svelte";
  import TestMode from "$lib/components/TestMode.svelte";
  import Soundboard from "$lib/components/Soundboard.svelte";

  let selected = $state(0);
  let page: "board" | "settings" | "sounds" = $state("board");
  let dropKey: number | null = $state(null);
  let keyEls: HTMLElement[] = $state([]);
  const AUDIO = /\.(mp3|wav|ogg|flac)$/i;

  onMount(() => {
    init();
    // Ziehen & Ablegen aus dem Explorer: Datei/Programm/Ordner auf eine Taste → Applikation
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "leave") return void (dropKey = null);
      // Soundboard-Seite: alle abgelegten Audiodateien in die Bibliothek
      if (page === "sounds") {
        const audio = p.type === "drop" ? p.paths.filter((x) => AUDIO.test(x)) : [];
        if (audio.length) invoke("add_sounds", { paths: audio }).catch((e) => lastError.set(String(e)));
        return;
      }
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

<main>
  <header>
    <div class="brand"><span class="logo">▦</span> MacroBoard</div>
    <div class="right">
      <StatusPill />
      <TestMode part="toggle" />
      <button class="gear" class:active={page === "sounds"} title="Soundboard"
        onclick={() => (page = page === "sounds" ? "board" : "sounds")}>
        {page === "sounds" ? "✕ Schließen" : "🎵 Soundboard"}
      </button>
      <button class="gear" class:active={page === "settings"} title="Einstellungen"
        onclick={() => (page = page === "settings" ? "board" : "settings")}>
        {page === "settings" ? "✕ Schließen" : "⚙ Einstellungen"}
      </button>
    </div>
  </header>

  <TestMode part="panel" />

  {#if $appState?.update_mode}
    <div class="banner">
      🔧 <b>Update-Modus</b> – Taste 1 war beim Einstecken gedrückt. Das Laufwerk CIRCUITPY ist für Windows
      beschreibbar, OLED-Icons werden nur angezeigt, nicht gespeichert. Für den Normalbetrieb Board ab- und
      wieder anstecken (ohne Taste 1).
    </div>
  {/if}

  {#if page === "settings"}
    <div class="settings">
      <div class="card">
        <h2>Einstellungen</h2>
        <BoardPanel />
      </div>
    </div>
  {:else if page === "sounds"}
    <div class="sounds"><Soundboard /></div>
  {:else}
  <div class="content">
    <div class="stage" class:dim={$appState?.connection !== "connected"}>
      <BoardView bind:selected bind:keyEls {dropKey} />
      <p class="hint droptip">Tipp: Programm, Verknüpfung, Datei oder Ordner aus dem Explorer auf eine Taste ziehen.</p>
    </div>
    <aside>
      {#if $appState?.config}
        <ProfileBar />
        <KeyEditor index={selected} onopensounds={() => (page = "sounds")} />
        <hr />
        <LedPanel />
      {:else}
        <p class="hint">Sobald das Board verbunden ist, kannst du hier Tasten und Beleuchtung einstellen.</p>
      {/if}
    </aside>
  </div>
  {/if}

  {#if $oledEditor !== null}
    <OledEditor index={$oledEditor} onclose={() => oledEditor.set(null)} />
  {/if}

  {#if $lastError || $appState?.last_error}
    <button class="toast" title="Schließen" onclick={() => { lastError.set(null); invoke("clear_error"); }}>
      ⚠ {$lastError || $appState?.last_error} ✕
    </button>
  {/if}
</main>

<style>
  main { height: 100vh; display: flex; flex-direction: column; }
  .right { display: flex; align-items: center; gap: 10px; }
  .gear { padding: 5px 12px; border-radius: 999px; font-size: 12px; }
  .settings { flex: 1; overflow-y: auto; display: flex; justify-content: center; padding: 28px; }
  .sounds { flex: 1; overflow-y: auto; display: flex; padding: 24px 28px; }
  .card {
    width: min(560px, 100%); display: flex; flex-direction: column; gap: 18px; align-self: flex-start;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); padding: 24px;
  }
  .card h2 { margin: 0; font-size: 18px; }
  header {
    display: flex; justify-content: space-between; align-items: center;
    padding: 14px 22px; border-bottom: 1px solid var(--border);
  }
  .brand { font-size: 18px; font-weight: 600; letter-spacing: 0.02em; }
  .logo {
    background: var(--accent-grad); -webkit-background-clip: text; background-clip: text;
    color: transparent; margin-right: 4px;
  }
  .content { flex: 1; display: grid; grid-template-columns: 1fr 360px; min-height: 0; }
  .stage { display: flex; flex-direction: column; gap: 14px; align-items: center; justify-content: center; padding: 24px; transition: opacity 0.3s; }
  .banner {
    margin: 12px 22px 0; padding: 10px 14px; border-radius: var(--radius-sm);
    background: rgba(245, 194, 17, 0.12); border: 1px solid var(--warn); font-size: 13px;
  }
  .stage.dim { opacity: 0.45; }
  aside {
    background: var(--panel); border-left: 1px solid var(--border);
    padding: 20px; overflow-y: auto; display: flex; flex-direction: column; gap: 16px;
    backdrop-filter: blur(8px);
  }
  hr { width: 100%; border: none; border-top: 1px solid var(--border); margin: 4px 0; }
  .toast {
    position: fixed; bottom: 18px; left: 50%; transform: translateX(-50%);
    background: #2a1620; border-color: var(--bad); color: var(--text);
  }
</style>
