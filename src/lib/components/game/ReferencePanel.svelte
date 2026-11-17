<script lang="ts">
  // Zone Référence de la fenêtre Partie : dans la base de référence, les parties qui
  // atteignent la position affichée (transpositions comprises), leur score et les
  // joueurs les plus notables qui l'ont eue. Double-clic ou Entrée sur une partie :
  // elle s'ouvre dans une nouvelle fenêtre.
  import { untrack } from "svelte";
  import GameList from "$lib/components/games/GameList.svelte";
  import ScoreBar from "./ScoreBar.svelte";
  import { rowHeight, settings } from "$lib/settings.svelte";
  import type { GameQuery, PositionTree } from "$lib/chess/types";

  type Props = {
    /** Base de référence (dossier) ; `null` si aucune. */
    base: string | null;
    baseName: string;
    fen: string;
    tree: PositionTree | null;
    /** Message à la place du contenu (pas de base, index absent, erreur). */
    message?: string;
    onopen: (id: number) => void;
  };
  let { base, baseName, fen, tree, message = "", onopen }: Props = $props();

  const fmt = (n: number) => n.toLocaleString("fr-FR");

  // La liste suit la position après une courte pause : parcourir une partie au
  // clavier ne relance pas une requête par coup.
  const PAUSE_MS = 150;
  let query = $state<GameQuery>({ position: untrack(() => fen), sort: "averageElo", descending: true });
  $effect(() => {
    const f = fen;
    if (f === untrack(() => query.position)) return;
    const t = setTimeout(() => (query = { ...query, position: f }), PAUSE_MS);
    return () => clearTimeout(t);
  });

  const pct = (points: number, n: number) => (n ? `${Math.round((points * 100) / n)} %` : "–");
</script>

<div class="reference">
  {#if message}
    <p class="message">{message}</p>
  {:else if tree && base}
    <div class="summary">
      <span class="tabular" title="Base de référence : {baseName}">
        <strong>{fmt(tree.games)}</strong> partie{tree.games > 1 ? "s" : ""}{#if baseName}<span class="muted"> · {baseName}</span>{/if}
      </span>
      {#if tree.games}
        <span class="bar"><ScoreBar score={tree.score} /></span>
      {/if}
    </div>
    {#if tree.players.length}
      <div class="players" aria-label="Joueurs les plus notables">
        <span class="label muted">Joueurs</span>
        {#each tree.players as p (p.id)}
          <span class="player" title="{p.name} : Elo {p.elo || 'inconnu'}, {fmt(p.games)} partie{p.games > 1 ? 's' : ''} dans cette position, score {pct(p.points, p.scored)}">
            {p.name}{#if p.elo}&nbsp;<span class="muted tabular">{p.elo}</span>{/if}&nbsp;<span class="muted tabular">({p.games})</span>
          </span>
        {/each}
      </div>
    {/if}
    <div class="list">
      {#key base}
        <GameList {base} bind:query rowHeight={rowHeight(settings.listDensity)} compact onopen={(id) => onopen(id)} />
      {/key}
    </div>
  {:else}
    <p class="message">Recherche des parties…</p>
  {/if}
</div>

<style>
  .reference {
    display: flex;
    flex-direction: column;
    height: 100%;
    font-size: var(--text-sm);
  }
  .message {
    margin: var(--space-3);
    color: var(--text-muted);
  }
  .summary {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1-5) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    white-space: nowrap;
  }
  .summary > span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .summary .bar {
    flex: 1;
    min-width: 6rem;
    max-width: 16rem;
  }
  .players {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: var(--space-0-5) var(--space-3);
    max-height: calc(2 * 18px + 2 * var(--space-1));
    overflow: hidden;
    line-height: 18px;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
  .player {
    white-space: nowrap;
  }
  .label {
    font-weight: var(--weight-medium);
  }
  .muted {
    color: var(--text-muted);
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
  }
</style>
