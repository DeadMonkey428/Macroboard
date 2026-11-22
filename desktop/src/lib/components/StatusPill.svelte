<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { appState } from "$lib/store";

  const view = $derived.by(() => {
    const s = $appState;
    if (!s) return { cls: "wait", text: "Startet …" };
    switch (s.connection) {
      case "connected":
        return s.dirty ? { cls: "live", text: `Live · ${s.port}` } : { cls: "ok", text: `Gespeichert · ${s.port}` };
      case "too_old":
        return { cls: "bad", text: `Firmware zu alt (${s.port}) – Board aktualisieren` };
      case "lost":
        return { cls: "bad", text: "Verbindung verloren – suche …" };
      default:
        return { cls: "wait", text: "Suche MacroBoard …" };
    }
  });
</script>

<div class="pill {view.cls}">
  <span class="dot"></span>{view.text}
  {#if $appState?.connection !== "connected"}
    <button onclick={() => invoke("rescan")}>Neu suchen</button>
  {/if}
</div>

<style>
  .pill {
    display: inline-flex; align-items: center; gap: 8px;
    padding: 5px 12px; border-radius: 999px; font-size: 12px;
    background: var(--surface-2); color: var(--text-dim);
  }
  .pill button { padding: 2px 8px; font-size: 11px; border-radius: 999px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--text-dim); }
  .ok .dot { background: var(--ok); }
  .live .dot { background: var(--accent-2); animation: pulse 1s ease-in-out infinite; }
  .live { color: var(--text); }
  .bad .dot { background: var(--bad); }
  .bad { color: var(--bad); }
  .wait .dot { background: var(--warn); animation: pulse 1.4s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.3; } }
</style>
