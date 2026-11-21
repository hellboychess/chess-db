<script lang="ts">
  // Barre de résultats : part des victoires des Blancs, des nulles et des victoires
  // des Noirs (les parties sans résultat ne comptent pas).
  import type { ResultScore } from "$lib/chess/types";
  import { t } from "$lib/i18n/index.svelte";

  let { score, label = true }: { score: ResultScore; label?: boolean } = $props();

  const n = $derived(score.whiteWins + score.draws + score.blackWins);
  const pct = (v: number) => (n ? (v * 100) / n : 0);
  const round = (v: number) => Math.round(pct(v));
  const title = $derived(
    n
      ? score.unknown
        ? t("lists.score.titleUnknown", { white: round(score.whiteWins), draws: round(score.draws), black: round(score.blackWins), unknown: score.unknown })
        : t("lists.score.title", { white: round(score.whiteWins), draws: round(score.draws), black: round(score.blackWins) })
      : t("lists.score.none"),
  );
</script>

<span class="bar" class:empty={!n} {title} role="img" aria-label={title}>
  {#if n}
    <span class="w" style:width="{pct(score.whiteWins)}%">{#if label && pct(score.whiteWins) >= 18}{round(score.whiteWins)}{/if}</span>
    <span class="d" style:width="{pct(score.draws)}%">{#if label && pct(score.draws) >= 18}{round(score.draws)}{/if}</span>
    <span class="b" style:width="{pct(score.blackWins)}%">{#if label && pct(score.blackWins) >= 18}{round(score.blackWins)}{/if}</span>
  {/if}
</span>

<style>
  .bar {
    display: flex;
    width: 100%;
    height: 14px;
    overflow: hidden;
    border: 1px solid var(--stat-border);
    border-radius: var(--radius-xs);
    font-size: 10px;
    line-height: 12px;
    font-variant-numeric: tabular-nums;
  }
  .bar.empty {
    border-style: dashed;
  }
  .bar span {
    flex: none;
    overflow: hidden;
    text-align: center;
    white-space: nowrap;
  }
  .w {
    background: var(--stat-white);
    color: #1c1d1f;
  }
  .d {
    background: var(--stat-draw);
    color: #ffffff;
  }
  .b {
    background: var(--stat-black);
    color: #e7e5e1;
  }
</style>
