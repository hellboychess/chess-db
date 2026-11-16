<script lang="ts">
  // Page provisoire (étape 4) : vérifie que le backend répond.
  // L'interface réelle arrive aux étapes 5 à 8 (design system, échiquier, liste).
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type DatabaseInfo = { path: string; games: number; players: number; events: number };

  let info = $state<DatabaseInfo | null>(null);
  let error = $state("");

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
    <p>{info.games.toLocaleString("fr-FR")} parties · {info.players.toLocaleString("fr-FR")} joueurs · {info.events.toLocaleString("fr-FR")} tournois</p>
    <p class="muted">{info.path}</p>
  {:else}
    <p class="muted">Ouverture de la base…</p>
  {/if}
  <p class="muted">
    Backend prêt. Ouvrez la console (clic droit → Inspecter) et utilisez
    <code>window.__TAURI__.core.invoke</code> : <code>get_database_info</code>, <code>import_pgn</code>,
    <code>get_games</code>, <code>get_game</code>.
  </p>
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    background: #1e1e1e;
    color: #e6e6e6;
  }
  main {
    padding: 2rem;
    max-width: 60rem;
  }
  .muted {
    color: #9a9a9a;
  }
  .error {
    color: #ff6b6b;
  }
  code {
    color: #c9d1ff;
  }
</style>
