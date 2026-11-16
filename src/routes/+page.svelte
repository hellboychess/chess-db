<script lang="ts">
  // Écran principal : la liste des parties de la base.
  // Double-clic ou Entrée sur une partie : ouverture dans la visionneuse.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import GameList from "$lib/components/games/GameList.svelte";
  import { getDatabaseInfo, inTauri } from "$lib/api";
  import type { DatabaseInfo, GameQuery } from "$lib/chess/types";

  let info = $state<DatabaseInfo | null>(null);
  let infoError = $state("");
  let query = $state<GameQuery>({ player: "", white: "", black: "", event: "", sort: "id", descending: false });
  let total = $state<number | null>(null);

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const filtered = $derived(!!(query.player || query.white || query.black || query.event));

  onMount(async () => {
    try {
      info = await getDatabaseInfo();
    } catch (e) {
      infoError = String(e);
    }
  });
</script>

<div class="library">
  <header class="bar">
    <h1>Parties</h1>
    <p class="count tabular" aria-live="polite">
      {#if total !== null && info}
        {#if filtered}
          {fmt(total)} sur {fmt(info.games)}
        {:else}
          {fmt(info.games)}
        {/if}
      {:else if infoError}
        <span class="error">{infoError}</span>
      {/if}
    </p>

    <label class="search">
      <span class="visually-hidden">Rechercher un joueur</span>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
      <input
        type="search"
        placeholder="Joueur, avec les Blancs ou les Noirs"
        bind:value={query.player}
        spellcheck="false"
        autocomplete="off"
      />
    </label>

    <nav class="links">
      <a href="/viewer">Visionneuse</a>
      <a href="/design">Design system</a>
    </nav>
  </header>

  <main class="table">
    <GameList bind:query bind:total onopen={(id) => goto(`/viewer?id=${id}`)} />
  </main>

  {#if !inTauri}
    <p class="note muted">Aperçu hors de l'app : base fictive de 300 000 parties.</p>
  {/if}
</div>

<style>
  .library {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    flex-wrap: wrap;
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border-subtle);
  }
  h1 {
    font-size: var(--text-lg);
  }
  .count {
    min-width: 8rem;
    color: var(--text-muted);
  }
  .error {
    color: var(--danger);
  }

  .search {
    position: relative;
    flex: 0 1 22rem;
    display: flex;
    align-items: center;
  }
  .search svg {
    position: absolute;
    left: var(--space-2);
    width: 14px;
    height: 14px;
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
    stroke-linecap: round;
    pointer-events: none;
  }
  .search input {
    width: 100%;
    height: var(--control-h);
    padding: 0 var(--space-2) 0 calc(var(--space-2) + 14px + var(--space-2));
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }
  .search input::placeholder {
    color: var(--text-muted);
  }

  .links {
    display: flex;
    gap: var(--space-4);
    margin-left: auto;
    font-size: var(--text-sm);
  }

  .table {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
    background: var(--bg-app);
  }

  .note {
    padding: var(--space-1) var(--space-4);
    border-top: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
</style>
