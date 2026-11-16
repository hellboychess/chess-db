<script lang="ts">
  // Page provisoire : vérifie que le backend répond.
  // L'interface réelle arrive aux étapes 7 et 8 (liste de parties, intégration).
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Badge from "$lib/components/ui/Badge.svelte";

  type DatabaseInfo = { path: string; games: number; players: number; events: number };

  let info = $state<DatabaseInfo | null>(null);
  let error = $state("");
  const fmt = (n: number) => n.toLocaleString("fr-FR");

  onMount(async () => {
    try {
      info = await invoke<DatabaseInfo>("get_database_info");
    } catch (e) {
      error = String(e);
    }
  });
</script>

<main>
  <h1>Chess DB</h1>
  {#if error}
    <p class="error">{error}</p>
  {:else if info}
    <div class="stats">
      <Badge>{fmt(info.games)} parties</Badge>
      <Badge>{fmt(info.players)} joueurs</Badge>
      <Badge>{fmt(info.events)} tournois</Badge>
    </div>
    <p class="muted path">{info.path}</p>
  {:else}
    <p class="muted">Ouverture de la base…</p>
  {/if}
  <p class="muted">
    Backend prêt. Console (clic droit → Inspecter) : <code>window.__TAURI__.core.invoke</code> avec
    <code>get_database_info</code>, <code>import_pgn</code>, <code>get_games</code>, <code>get_game</code>.
  </p>
  <p><a href="/viewer">Ouvrir la visionneuse</a></p>
  <p><a href="/design">Design system</a></p>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: 60rem;
    padding: var(--space-8) var(--space-6);
  }
  .stats {
    display: flex;
    gap: var(--space-2);
  }
  .path {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }
  .error {
    color: var(--danger);
  }
  code {
    color: var(--accent);
  }
</style>
