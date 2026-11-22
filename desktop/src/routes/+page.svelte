<script lang="ts">
  import "../theme.css";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { appState, init, lastError } from "$lib/store";
  import BoardView from "$lib/components/BoardView.svelte";
  import KeyEditor from "$lib/components/KeyEditor.svelte";
  import LedPanel from "$lib/components/LedPanel.svelte";
  import StatusPill from "$lib/components/StatusPill.svelte";

  let selected = $state(0);
  onMount(() => {
    init();
  });
</script>

<main>
  <header>
    <div class="brand"><span class="logo">▦</span> MacroBoard</div>
    <StatusPill />
  </header>

  <div class="content">
    <div class="stage" class:dim={$appState?.connection !== "connected"}>
      <BoardView bind:selected />
    </div>
    <aside>
      {#if $appState?.config}
        <KeyEditor index={selected} />
        <hr />
        <LedPanel />
      {:else}
        <p class="hint">Sobald das Board verbunden ist, kannst du hier Tasten und Beleuchtung einstellen.</p>
      {/if}
    </aside>
  </div>

  {#if $lastError || $appState?.last_error}
    <button class="toast" title="Schließen" onclick={() => { lastError.set(null); invoke("clear_error"); }}>
      ⚠ {$lastError || $appState?.last_error} ✕
    </button>
  {/if}
</main>

<style>
  main { height: 100vh; display: flex; flex-direction: column; }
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
  .stage { display: flex; align-items: center; justify-content: center; padding: 24px; transition: opacity 0.3s; }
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
