<script lang="ts" module>
  /** Hauteur du bandeau de l'analyse sous l'échiquier (en-tête et courbe), en px. */
  export const REVIEW_CHART_H = 118;
</script>

<script lang="ts">
  // Courbe d'évaluation de toute la partie, sous l'échiquier, façon lichess : les
  // chances de gain des Blancs à chaque demi-coup (en haut, avantage aux Blancs ;
  // la partie claire sous la courbe est leur part), les débuts du milieu de partie
  // et de la finale, les coups jugés en couleur (imprécision bleue, erreur orange,
  // gaffe rouge) et le coup affiché. Un clic va au coup. Pendant l'analyse, la
  // courbe se remplit et l'en-tête montre l'avancement.
  import { formatDuration, judgmentSign, qualityLabel, reviewDate } from "$lib/review";
  import { endText } from "$lib/chess/notation";
  import { fmt, t } from "$lib/i18n/index.svelte";
  import type { GameReviewEvent, ReviewView } from "$lib/chess/types";

  type Props = {
    view: ReviewView | null;
    /** Analyse en cours. */
    progress: GameReviewEvent | null;
    /** Demi-coup affiché, s'il est sur la ligne principale analysée. */
    current: number | null;
    /** Demi-coups de l'analyse qui correspondent encore à la partie. */
    valid: number;
    /** Écriture d'un demi-coup (« 23. Cc3 », « 23… Fe7 »). */
    moveLabel: (ply: number) => string;
    onply: (ply: number) => void;
    onannotate?: () => void;
    onredo?: () => void;
    onstop?: () => void;
    onclose?: () => void;
    /** Les annotations ont déjà été ajoutées à la partie. */
    annotated?: boolean;
  };
  let { view, progress, current, valid, moveLabel, onply, onannotate, onredo, onstop, onclose, annotated = false }: Props = $props();

  let width = $state(0);
  const H = 82;
  const PAD = 4;
  const positions = $derived(view?.review.positions ?? []);
  const total = $derived(progress && !progress.finished ? progress.total : Math.max(positions.length, 2));
  const x = (i: number) => PAD + (i * (width - 2 * PAD)) / Math.max(1, total - 1);
  // En haut : avantage aux Blancs.
  const y = (c: number) => H / 2 - (c * (H / 2 - 3));
  const path = $derived(positions.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(p.chances).toFixed(1)}`).join(""));
  const area = $derived(positions.length ? `${path}L${x(positions.length - 1).toFixed(1)},${H}L${x(0).toFixed(1)},${H}Z` : "");
  const running = $derived(!!progress && !progress.finished);

  let hover = $state<number | null>(null);
  function plyAt(e: PointerEvent): number | null {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const i = Math.round(((e.clientX - r.left - PAD) * (total - 1)) / Math.max(1, r.width - 2 * PAD));
    return i >= 0 && i < positions.length ? i : null;
  }

  function evalText(i: number): string {
    const p = positions[i];
    if (!p) return "";
    if (p.end) return endText(p.end);
    if (p.mate !== undefined) return `#${p.mate}`;
    const v = (p.cp ?? 0) / 100;
    return `${v > 0 ? "+" : v < 0 ? "−" : ""}${fmt(Math.abs(v), { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  }
  const tip = $derived.by(() => {
    if (hover === null) return "";
    const p = positions[hover];
    const mv = hover === 0 ? t("review.chart.start") : moveLabel(hover) + (p?.judgment ? judgmentSign[p.judgment] : "");
    return t("review.chart.tip", { move: mv, evaluation: evalText(hover) });
  });
  const remaining = $derived(
    running && progress && progress.done > 2 ? formatDuration((progress.elapsedMs / progress.done) * (progress.total - progress.done)) : "",
  );
  const stale = $derived(!!view && !running && (view.stale || valid < view.moves.length));
</script>

<section class="review" aria-label={t("review.chart.section")} style:height="{REVIEW_CHART_H}px">
  <header class="head">
    {#if running && progress}
      <span class="status" aria-live="polite">
        {remaining
          ? t("review.chart.progressLeft", { done: progress.done, total: progress.total, left: remaining })
          : t("review.chart.progress", { done: progress.done, total: progress.total })}
      </span>
      <span class="bar" aria-hidden="true"><span style:width="{(progress.done * 100) / Math.max(1, progress.total)}%"></span></span>
      <button class="act" onclick={onstop}>{t("common.stop")}</button>
    {:else if view}
      <span class="status" title={t("review.chart.analyzedOn", { date: reviewDate(view.date) })}>
        {view.saved
          ? t("review.chart.summary", { engine: view.engine, quality: qualityLabel(view.settings.seconds, view.settings.profile) })
          : t("review.chart.summaryUnsaved", { engine: view.engine, quality: qualityLabel(view.settings.seconds, view.settings.profile) })}
      </span>
      {#if stale}<span class="stale" title={t("review.chart.staleTitle")}>{t("review.chart.stale")}</span>{/if}
      <span class="push"></span>
      {#if onannotate && !stale}
        <button class="act" onclick={onannotate} disabled={annotated} title={t("review.chart.annotateTitle")}>
          {annotated ? t("review.chart.annotated") : t("review.chart.annotate")}
        </button>
      {/if}
      <button class="act" onclick={onredo}>{t("review.chart.redo")}</button>
    {/if}
    {#if !running}
      <button class="close" onclick={onclose} aria-label={t("review.chart.hide")} title={t("review.chart.hideTitle")}>×</button>
    {/if}
  </header>

  <div class="plot" bind:clientWidth={width}>
    {#if width > 0}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <svg
        viewBox="0 0 {width} {H}"
        width={width}
        height={H}
        role="img"
        aria-label={t("review.chart.label")}
        onpointermove={(e) => (hover = plyAt(e))}
        onpointerleave={() => (hover = null)}
        onclick={(e) => {
          const i = plyAt(e as unknown as PointerEvent);
          if (i !== null) onply(i);
        }}
      >
        <rect class="dark" x="0" y="0" width={width} height={H} />
        {#if area}<path class="light" d={area} />{/if}
        <line class="mid" x1="0" x2={width} y1={H / 2} y2={H / 2} />
        {#each [[view?.review.middlegame, t("review.phase.middlegame")], [view?.review.endgame, t("review.phase.endgame")]] as [at, label] (label)}
          {#if typeof at === "number" && at > 0 && at < positions.length}
            <line class="phase" x1={x(at)} x2={x(at)} y1="0" y2={H} />
            <text class="phase-label" x={x(at) + 3} y="10">{label}</text>
          {/if}
        {/each}
        {#if path}<path class="curve" d={path} />{/if}
        {#each positions as p, i (i)}
          {#if p.judgment}
            <circle class="dot {p.judgment}" cx={x(i)} cy={y(p.chances)} r="3.2" />
          {/if}
        {/each}
        {#if current !== null && current < positions.length}
          <line class="cursor" x1={x(current)} x2={x(current)} y1="0" y2={H} />
        {/if}
        {#if hover !== null}
          <line class="hover" x1={x(hover)} x2={x(hover)} y1="0" y2={H} />
        {/if}
      </svg>
      {#if hover !== null}
        <span class="tip" style:left="{Math.min(width - 120, Math.max(0, x(hover) - 50))}px">{tip}</span>
      {/if}
    {/if}
  </div>
</section>

<style>
  .review {
    display: flex;
    flex-direction: column;
    flex: none;
    gap: 4px;
    padding: 2px 0 4px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 24px;
    min-width: 0;
    font-size: var(--text-sm);
  }
  .status {
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .stale {
    padding: 0 6px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--warning) 20%, transparent);
    color: var(--warning);
    font-size: var(--text-xs);
  }
  .push {
    flex: 1;
  }
  .bar {
    flex: 1;
    height: 4px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--bg-hover);
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--success);
    transition: width 0.25s;
  }
  .act {
    flex: none;
    height: 22px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .act:hover:not(:disabled) {
    background: var(--bg-hover);
  }
  .act:disabled {
    color: var(--text-muted);
    cursor: default;
  }
  .close {
    flex: none;
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font-size: 16px;
    line-height: 1;
    cursor: pointer;
  }
  .close:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .plot {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  svg {
    display: block;
    border-radius: var(--radius-sm);
    cursor: pointer;
  }
  /* Comme la jauge : sombre en haut (part des Noirs), clair dessous (part des Blancs). */
  .dark {
    fill: #3a3835;
  }
  .light {
    fill: #d9d7d2;
  }
  .mid {
    stroke: rgba(128, 128, 128, 0.6);
    stroke-dasharray: 3 3;
  }
  .curve {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.4;
  }
  .phase {
    stroke: rgba(160, 160, 160, 0.8);
    stroke-dasharray: 2 3;
  }
  .phase-label {
    fill: #a8a6a1;
    font-size: 9px;
  }
  .dot {
    stroke: #fff;
    stroke-width: 0.8;
  }
  .dot.inaccuracy {
    fill: var(--nag-dubious);
  }
  .dot.mistake {
    fill: var(--nag-mistake);
  }
  .dot.blunder {
    fill: var(--nag-blunder);
  }
  .cursor {
    stroke: var(--accent);
    stroke-width: 2;
  }
  .hover {
    stroke: rgba(255, 255, 255, 0.5);
  }
  .tip {
    position: absolute;
    top: -2px;
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
    color: var(--text-primary);
    font-size: var(--text-xs);
    white-space: nowrap;
    pointer-events: none;
  }
</style>
