<script lang="ts">
  // Écran principal : la liste des parties de la base.
  // Double-clic ou Entrée sur une partie : la vue de la partie (échiquier + notation)
  // s'ouvre par-dessus la liste, qui reste en place avec ses filtres, son tri et sa
  // position. L'ouverture est une entrée d'historique (routage « superficiel ») :
  // Échap, le bouton « Parties » ou le retour arrière ramènent à la liste.
  import { pushState, replaceState } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, tick } from "svelte";
  import GameList from "$lib/components/games/GameList.svelte";
  import GameView from "$lib/components/game/GameView.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import ImportDialog from "$lib/components/import/ImportDialog.svelte";
  import { getDatabaseInfo, getGame, inTauri } from "$lib/api";
  import type { DatabaseInfo, Game, GameQuery } from "$lib/chess/types";

  let info = $state<DatabaseInfo | null>(null);
  let infoError = $state("");
  let query = $state<GameQuery>({ player: "", white: "", black: "", event: "", sort: "id", descending: false });
  let total = $state<number | null>(null);

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const filtered = $derived(!!(query.player || query.white || query.black || query.event));

  async function loadInfo() {
    try {
      info = await getDatabaseInfo();
      infoError = "";
    } catch (e) {
      infoError = String(e);
    }
  }
  onMount(loadInfo);

  // --- Import ---
  let importer: ImportDialog;
  function onImported() {
    loadInfo();
    list.refresh();
  }

  // --- Partie ouverte ---
  let list: GameList;
  const opened = $derived(page.state.game ?? null);
  let game = $state<Game | null>(null);
  let loading = $state(false);
  let openError = $state("");
  let request = 0;

  // Charge la partie demandée par l'historique ; ignore les réponses dépassées.
  $effect(() => {
    const target = opened;
    if (!target) {
      game = null;
      openError = "";
      return;
    }
    const n = ++request;
    loading = true;
    openError = "";
    getGame(target.id)
      .then((g) => n === request && (game = g))
      .catch((e) => n === request && (openError = String(e)))
      .finally(() => n === request && (loading = false));
  });

  // Retour à la liste : le focus clavier y revient.
  let wasOpen = false;
  $effect(() => {
    const isOpen = !!opened;
    if (wasOpen && !isOpen) tick().then(() => list?.focus());
    wasOpen = isOpen;
  });

  const open = (id: number, index: number) => pushState("", { game: { id, index } });
  const back = () => history.back();

  async function step(delta: number) {
    if (!opened) return;
    const next = await list.selectAt(opened.index + delta);
    // Remplace l'entrée d'historique : un seul retour ramène toujours à la liste.
    if (next && next.index !== opened.index) replaceState("", { game: next });
  }
</script>

<div class="library" inert={!!opened}>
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

    <Button variant="primary" onclick={() => importer.start()}>Importer un PGN</Button>

    <nav class="links">
      <a href="/viewer">Visionneuse</a>
      <a href="/design">Design system</a>
    </nav>
  </header>

  {#if info?.notice}
    <p class="notice" role="status">{info.notice}</p>
  {/if}

  <main class="table">
    <GameList bind:this={list} bind:query bind:total onopen={open} />
  </main>

  {#if !inTauri}
    <p class="note muted">Aperçu hors de l'app : base fictive de 300 000 parties.</p>
  {/if}
</div>

<ImportDialog bind:this={importer} onimported={onImported} />

{#if opened}
  <section class="game-layer" aria-label="Partie">
    {#if game}
      <GameView
        {game}
        {loading}
        position={total !== null ? { index: opened.index, total } : null}
        onback={back}
        onprevgame={() => step(-1)}
        onnextgame={() => step(1)}
      >
        {#snippet footer()}
          {#if openError}<p class="error">Impossible d'ouvrir la partie : {openError}</p>{/if}
        {/snippet}
      </GameView>
    {:else if openError}
      <div class="layer-message">
        <p class="error">Impossible d'ouvrir la partie : {openError}</p>
        <Button onclick={back}>Retour aux parties</Button>
      </div>
    {:else}
      <p class="layer-message muted">Ouverture de la partie…</p>
    {/if}
  </section>
{/if}

<style>
  .game-layer {
    position: fixed;
    inset: 0;
    z-index: 1;
    overflow-y: auto;
    background: var(--bg-app);
  }
  .layer-message {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-12) var(--space-4);
    text-align: center;
  }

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

  .notice {
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--warning-subtle);
    color: var(--text-primary);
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
