<script lang="ts">
  // Arbre d'ouvertures de la position affichée : les coups joués dans la base de
  // référence, avec le nombre de parties, la répartition des résultats, le score du
  // camp qui joue, l'Elo moyen de ceux qui ont joué le coup et la dernière année.
  // Un clic (ou Entrée) joue le coup sur l'échiquier.
  import Signs from "./Signs.svelte";
  import ScoreBar from "./ScoreBar.svelte";
  import { sanParts } from "$lib/chess/notation";
  import { figurineStyle } from "$lib/settings.svelte";
  import { fmt, t, tParts } from "$lib/i18n/index.svelte";
  import type { LegalMove, PositionTree, ResultScore } from "$lib/chess/types";

  type Props = {
    tree: PositionTree | null;
    /** Le trait est aux Blancs dans la position affichée. */
    white: boolean;
    /** Demi-coups joués depuis le début de la partie affichée. */
    ply: number;
    /** Message à la place de l'arbre (pas de base, index absent, erreur). */
    message?: string;
    /** Calcul en cours : l'arbre affiché est celui de la position précédente. */
    loading?: boolean;
    onplay: (move: LegalMove) => void;
  };
  let { tree, white, ply, message = "", loading = false, onplay }: Props = $props();

  const style = $derived(figurineStyle());

  /** Score du camp qui joue le coup, en %, sur les parties qui ont un résultat. */
  function moverScore(s: ResultScore): string {
    const n = s.whiteWins + s.draws + s.blackWins;
    if (!n) return "–";
    const won = white ? s.whiteWins : s.blackWins;
    return `${Math.round(((won + s.draws / 2) * 100) / n)} %`;
  }
  const share = (games: number) => (tree && tree.games ? `${Math.round((games * 100) / tree.games)} %` : "");
</script>

<div class="tree" aria-busy={loading}>
  {#if message}
    <p class="message">{message}</p>
  {:else if tree}
    <div class="summary">
      <span class="tabular"
        >{#each tParts("engine.gamesCount", { count: tree.games }) as part, k (k)}{#if typeof part === "string"}{part}{:else}<strong>{fmt(tree.games)}</strong>{/if}{/each}</span
      >
      {#if tree.games}
        <span class="bar"><ScoreBar score={tree.score} /></span>
      {/if}
    </div>
    {#if tree.moves.length}
      <div class="table" role="group" aria-label={t("engine.tree.movesAria")}>
        <div class="row head" aria-hidden="true">
          <span>{t("engine.tree.move")}</span>
          <span class="end">{t("engine.tree.games")}</span>
          <span class="end" title={t("engine.tree.share")}>%</span>
          <span title={t("engine.tree.resultsTitle")}>{t("engine.tree.results")}</span>
          <span class="end" title={t("engine.tree.scoreTitle")}>{t("engine.tree.score")}</span>
          <span class="end" title={t("engine.tree.eloTitle")}>{t("engine.tree.elo")}</span>
          <span class="end" title={t("engine.tree.yearTitle")}>{t("engine.tree.year")}</span>
        </div>
        {#each tree.moves as m (m.move.uci)}
          <button
            class="row move"
            aria-label={t("engine.tree.moveLabel", {
              san: m.move.san,
              games: fmt(m.games),
              score: moverScore(m.score),
              elo: m.averageElo || t("engine.eloUnknown"),
            })}
            title={t("engine.tree.play")}
            onclick={() => onplay(m.move)}
          >
            <span class="san"><Signs parts={sanParts(m.move.san, style)} /></span>
            <span class="end tabular">{fmt(m.games)}</span>
            <span class="end tabular muted">{share(m.games)}</span>
            <span class="bar"><ScoreBar score={m.score} label={false} /></span>
            <span class="end tabular">{moverScore(m.score)}</span>
            <span class="end tabular muted" title={m.ratedGames ? t("engine.tree.ratedGames", { games: fmt(m.ratedGames) }) : t("engine.tree.eloUnknown")}>{m.averageElo || "–"}</span>
            <span class="end tabular muted">{m.lastYear || "–"}</span>
          </button>
        {/each}
      </div>
    {/if}
    <p class="foot muted">
      {#if tree.games === 0}
        {#if ply > tree.depth}{t("engine.tree.noneDepth", { depth: tree.depth })}{:else}{t("engine.tree.none")}{/if}
      {:else if tree.ended}
        {t("engine.tree.ended", { count: tree.ended })}
      {/if}
    </p>
  {:else}
    <p class="message">{t("engine.tree.computing")}</p>
  {/if}
</div>

<style>
  .tree {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: auto;
    font-size: var(--text-sm);
  }
  .tree[aria-busy="true"] .table {
    opacity: 0.75;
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
  }
  .summary .bar {
    flex: 1;
    max-width: 16rem;
  }
  .table {
    display: flex;
    flex-direction: column;
    min-width: 380px;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(4.5rem, 1fr) 4.5rem 2.75rem minmax(5rem, 1.6fr) 3.25rem 3rem 3.25rem;
    align-items: center;
    gap: var(--space-2);
    height: 24px;
    padding: 0 var(--space-2);
  }
  .head {
    position: sticky;
    top: 0;
    z-index: 1;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
  }
  .move {
    width: 100%;
    border: 0;
    border-bottom: 1px solid var(--border-subtle);
    background: none;
    color: var(--text-primary);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .move:hover {
    background: var(--bg-hover);
  }
  .move:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .san {
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }
  .end {
    text-align: right;
  }
  .muted {
    color: var(--text-muted);
  }
  .foot {
    margin: var(--space-2);
    font-size: var(--text-xs);
  }
  .foot:empty {
    display: none;
  }
</style>
