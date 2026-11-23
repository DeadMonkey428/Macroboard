<script lang="ts">
  // Test-Modus: Schalter (part "toggle", in der Kopfzeile) bzw. Hinweis + Liste (part "panel").
  import { invoke } from "@tauri-apps/api/core";
  import { appState, lastError, testLog } from "$lib/store";

  let { part }: { part: "toggle" | "panel" } = $props();
  const on = $derived(!!$appState?.test_mode);
  const supported = $derived($appState?.connection === "connected" && ($appState?.proto ?? 0) >= 5 && !$appState?.update_mode);

  async function toggle() {
    try {
      await invoke("set_test_mode", { on: !on });
      if (!on) testLog.set([]);
    } catch (e) {
      lastError.set(String(e));
    }
  }
</script>

{#if part === "toggle"}
  <button class="toggle" class:on disabled={!supported && !on} onclick={toggle}
    title={supported ? "Tasten nur anzeigen, nichts ausführen" : "Braucht Firmware 0.8 (⚙ Einstellungen → Firmware aktualisieren)"}>
    🧪 Test-Modus{on ? ": an" : ""}
  </button>
{:else if on}
  <div class="panel">
    <div class="head">
      🧪 <b>Test-Modus</b> – Tasten werden nur angezeigt: das Board tippt nichts, Programme starten nicht.
      <button onclick={toggle}>Beenden</button>
    </div>
    {#if $testLog.length}
      <ol>
        {#each $testLog as e}
          <li><span class="time">{e.time}</span> Taste {e.key + 1} → {e.text} <span class="sim">(simuliert)</span></li>
        {/each}
      </ol>
    {:else}
      <p>Drück eine Taste am Board.</p>
    {/if}
  </div>
{/if}

<style>
  .toggle { padding: 5px 12px; border-radius: 999px; font-size: 12px; }
  .toggle.on { background: var(--warn); color: var(--bg); border-color: var(--warn); }
  .panel {
    margin: 0 var(--gap); padding: 10px 14px; border-radius: var(--radius-sm);
    border: 1px solid var(--warn); background: var(--panel); font-size: 13px;
  }
  .head { display: flex; align-items: center; gap: 10px; color: var(--warn); }
  .head button { margin-left: auto; }
  ol { list-style: none; margin: 8px 0 0; padding: 0; max-height: 132px; overflow-y: auto; }
  li { padding: 2px 0; color: var(--text); }
  .time { font-family: var(--font-mono); color: var(--text-dim); margin-right: 6px; }
  .sim { color: var(--text-dim); }
  p { margin: 8px 0 0; color: var(--text-dim); }
</style>
