<script lang="ts">
  // Test-Modus: Knopf in der Navigationsleiste (part "toggle") bzw. Protokoll statt Editor (part "panel").
  import { invoke } from "@tauri-apps/api/core";
  import { appState, lastError, testLog } from "$lib/store";
  import Icon from "./Icon.svelte";

  let { part, onopen }: { part: "toggle" | "panel"; onopen?: () => void } = $props();
  const on = $derived(!!$appState?.test_mode);
  const supported = $derived($appState?.connection === "connected" && ($appState?.proto ?? 0) >= 5 && !$appState?.update_mode);

  async function toggle() {
    const starting = !on; // vor dem await merken – ein Zustands-Update kann `on` schon umgestellt haben
    try {
      await invoke("set_test_mode", { on: starting });
      if (starting) {
        testLog.set([]);
        onopen?.();
      }
    } catch (e) {
      lastError.set(String(e));
    }
  }
</script>

{#if part === "toggle"}
  <button class="rail-btn" class:is-on={on} aria-pressed={on} disabled={!supported && !on} onclick={toggle}
    title={supported ? "Tasten nur anzeigen, nichts ausführen" : "Braucht Firmware 0.8 (Optionen → Firmware aktualisieren)"}>
    <Icon name="flask" />Test
  </button>
{:else}
  <div class="test-h">
    <span class="live" aria-hidden="true"></span>
    <div style="flex:1"><div class="ctx-title">Test-Modus</div><div class="ctx-sub">Das Board tippt nichts, Programme starten nicht.</div></div>
    <button class="btn btn-sm" onclick={toggle}>Beenden</button>
  </div>
  <div class="log" aria-live="polite">
    {#each $testLog as e}
      <div class="log-row"><span class="dim">{e.time}</span><span>T{e.key + 1}</span><span class="grow">{e.text}</span></div>
    {:else}
      <div class="ctx-sub" style="padding:8px">Drück eine Taste am Board.</div>
    {/each}
  </div>
  <div class="side-foot">
    <span class="ctx-sub">{$testLog.length} Ereignisse</span>
    <button class="btn btn-sm btn-ghost" onclick={() => testLog.set([])}>Protokoll leeren</button>
  </div>
{/if}

<style>
  .log-row { grid-template-columns: 62px 34px minmax(0, 1fr); }
  .rail-btn[disabled] { opacity: 0.35; cursor: default; }
</style>
