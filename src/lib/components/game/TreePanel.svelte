<script lang="ts">
  // Arbre d'ouvertures de la position affichée : les coups joués dans la base de
  // référence, avec le nombre de parties, la répartition des résultats, le score du
  // camp qui joue, l'Elo moyen de ceux qui ont joué le coup et la dernière année.
  // Un clic (ou Entrée) joue le coup sur l'échiquier.
  import Signs from "./Signs.svelte";
  import ScoreBar from "./ScoreBar.svelte";
  import { sanParts } from "$lib/chess/notation";
  import { figurineStyle } from "$lib/settings.svelte";
  import type { LegalMove, PositionTree, ResultScore } from "$lib/chess/types";

  type Props = {
    tree: PositionTree | null;
    /** Le trait est aux Blancs dans la position affichée. */
    white: boolean;
    /** Coups de la partie depuis la position affichée (UCI), le premier étant la suite principale. */
    gameMoves: string[];
    /** Demi-coups joués depuis le début de la partie affichée. */
    ply: number;
    /** Message à la place de l'arbre (pas de base, index absent, erreur). */
    message?: string;
    /** Calcul en cours : l'arbre affiché est celui de la position précédente. */
    loading?: boolean;
    onplay: (move: LegalMove) => void;
  };
  let { tree, white, gameMoves, ply, message = "", loading = false, onplay }: Props = $props();

  const style = $derived(figurineStyle());
  const fmt = (n: number) => n.toLocaleString("fr-FR");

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
      <span class="tabular"><strong>{fmt(tree.games)}</strong> partie{tree.games > 1 ? "s" : ""}</span>
      {#if tree.games}
        <span class="bar"><ScoreBar score={tree.score} /></span>
      {/if}
    </div>
    {#if tree.moves.length}
      <div class="table" role="group" aria-label="Coups joués dans cette position">
        <div class="row head" aria-hidden="true">
          <span>Coup</span>
          <span class="end">Parties</span>
          <span class="end" title="Part des parties de la position">%</span>
          <span title="Résultats : Blancs, nulles, Noirs">Résultats</span>
          <span class="end" title="Score du camp qui joue le coup">Score</span>
          <span class="end" title="Elo moyen des joueurs qui ont joué le coup">Elo</span>
          <span class="end" title="Dernière année où le coup a été joué">Année</span>
        </div>
        {#each tree.moves as m (m.move.uci)}
          {@const inGame = gameMoves.indexOf(m.move.uci)}
          <button
            class="row move"
            class:main={inGame === 0}
            class:variation={inGame > 0}
            aria-label="{m.move.san} : {fmt(m.games)} parties, score {moverScore(m.score)}, Elo moyen {m.averageElo || 'inconnu'}"
            title={inGame === 0 ? "Coup de la partie" : inGame > 0 ? "Coup d'une variante de la partie" : "Jouer ce coup"}
            onclick={() => onplay(m.move)}
          >
            <span class="san">{#if inGame >= 0}<span class="mark" aria-hidden="true">▸</span>{/if}<Signs parts={sanParts(m.move.san, style)} /></span>
            <span class="end tabular">{fmt(m.games)}</span>
            <span class="end tabular muted">{share(m.games)}</span>
            <span class="bar"><ScoreBar score={m.score} label={false} /></span>
            <span class="end tabular">{moverScore(m.score)}</span>
            <span class="end tabular muted" title={m.ratedGames ? `Sur ${fmt(m.ratedGames)} parties avec Elo` : "Elo inconnu"}>{m.averageElo || "–"}</span>
            <span class="end tabular muted">{m.lastYear || "–"}</span>
          </button>
        {/each}
      </div>
    {/if}
    <p class="foot muted">
      {#if tree.games === 0}
        Aucune partie de la base n'atteint cette position{#if ply > tree.depth}
          : l'index ne couvre que les {tree.depth} premiers demi-coups des parties{/if}.
      {:else if tree.ended}
        {fmt(tree.ended)} partie{tree.ended > 1 ? "s s'arrêtent" : " s'arrête"} dans cette position.
      {/if}
    </p>
  {:else}
    <p class="message">Calcul de l'arbre…</p>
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
  .move.main {
    background: var(--bg-selected);
  }
  .san {
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }
  .mark {
    margin-right: 2px;
    color: var(--accent);
    font-size: 10px;
  }
  .variation .mark {
    color: var(--text-muted);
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
