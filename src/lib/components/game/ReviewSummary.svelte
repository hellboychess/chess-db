<script lang="ts">
  // Bilan de l'analyse, par joueur, façon lichess : imprécisions (bleu), erreurs
  // (orange), gaffes (rouge), perte moyenne en centièmes et précision, de la partie
  // puis par phase (ouverture, milieu de partie, finale), en vert quand elle est bonne
  // et en rouge quand elle est faible. Un clic sur une ligne va au coup suivant de
  // cette sorte pour ce joueur.
  import type { Judgment, PlayerReport, Review } from "$lib/chess/types";
  import { lower, t, type PlainKey } from "$lib/i18n/index.svelte";

  type Props = {
    review: Review;
    white: string;
    black: string;
    onnext: (white: boolean, judgment: Judgment) => void;
  };
  let { review, white, black, onnext }: Props = $props();

  const rows: {
    key: Judgment;
    label: "review.summary.inaccuracy" | "review.summary.mistake" | "review.summary.blunder";
    field: "inaccuracies" | "mistakes" | "blunders";
  }[] = [
    { key: "inaccuracy", label: "review.summary.inaccuracy", field: "inaccuracies" },
    { key: "mistake", label: "review.summary.mistake", field: "mistakes" },
    { key: "blunder", label: "review.summary.blunder", field: "blunders" },
  ];
  const phaseNames: PlainKey[] = ["review.phase.opening", "review.phase.middle", "review.phase.endgame"];
  const pct = (v: number | null) => (v === null ? "–" : t("review.summary.percent", { n: Math.round(v) }));
  const grade = (v: number | null) => (v === null ? "" : v >= 85 ? "good" : v < 65 ? "poor" : "");
</script>

{#snippet player(r: PlayerReport, name: string, isWhite: boolean)}
  <div class="player">
    <p class="name">
      <span class="side" class:white={isWhite} aria-hidden="true"></span><span class="pname">{name || t(isWhite ? "common.white" : "common.black")}</span>
      <strong class="accuracy tabular {grade(r.accuracy)}" title={t("review.summary.accuracyTitle")}>{pct(r.accuracy)}</strong>
    </p>
    <p class="counts">
      {#each rows as row (row.key)}
        {@const n = r[row.field]}
        <button class="row {row.key}" disabled={!n} onclick={() => onnext(isWhite, row.key)} title={n ? t("review.summary.nextTitle") : undefined}>
          <span class="count tabular">{n}</span>{" "}{t(row.label, { count: n })}
        </button>
      {/each}
    </p>
    <p class="phases">
      <span title={t("review.summary.acplTitle")}>{t("review.summary.acpl")} <span class="tabular">{r.acpl ?? "–"}</span></span>
      {#each phaseNames as label, i (label)}
        {@const v = r.phases[i] ?? null}
        <span class={grade(v)} title={t("review.summary.phaseTitle", { phase: lower(t(label)) })}>{t(label)} <span class="tabular">{pct(v)}</span></span>
      {/each}
    </p>
  </div>
{/snippet}

<section class="summary" aria-label={t("review.summary.label")}>
  {@render player(review.white, white, true)}
  {@render player(review.black, black, false)}
</section>

<style>
  .summary {
    display: grid;
    flex: none;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
    padding: var(--space-1-5) var(--space-3);
    /* Frontière nette avec la notation au-dessus : trait épais et fond surélevé. */
    border-top: 2px solid var(--border-strong);
    background: var(--bg-elevated);
    font-size: var(--text-sm);
  }
  .player {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  p {
    margin: 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: var(--space-1-5);
    min-width: 0;
    color: var(--text-primary);
    font-weight: var(--weight-semibold);
    white-space: nowrap;
  }
  .pname {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .side {
    flex: none;
    width: 9px;
    height: 9px;
    border: 1px solid var(--border-strong);
    border-radius: 50%;
    background: #2b2a28;
  }
  .side.white {
    background: #f2f1ec;
  }
  .accuracy {
    flex: none;
    color: var(--text-primary);
    font-size: var(--text-md);
  }
  .good {
    color: var(--success);
  }
  .poor {
    color: var(--danger);
  }
  .counts {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
  }
  .row {
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-secondary);
    font: inherit;
    white-space: nowrap;
  }
  button.row:not(:disabled) {
    cursor: pointer;
  }
  button.row:not(:disabled):hover {
    text-decoration: underline;
  }
  .count {
    font-weight: var(--weight-bold);
  }
  .inaccuracy .count {
    color: var(--nag-dubious);
  }
  .mistake .count {
    color: var(--nag-mistake);
  }
  .blunder .count {
    color: var(--nag-blunder);
  }
  .row:disabled {
    color: var(--text-muted);
  }
  .row:disabled .count {
    color: var(--text-muted);
  }
  .phases {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
