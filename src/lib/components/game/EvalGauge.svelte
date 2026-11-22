<script lang="ts" module>
  import type { EngineScore } from "$lib/chess/types";

  /**
   * Part des Blancs dans la jauge, de 0 à 100 : leurs chances de gain d'après
   * l'évaluation (courbe logistique, la même méthode que lichess ; écrite ici,
   * pas reprise de leur code). Un mat donne la jauge entière au camp qui mate.
   */
  export function whiteShare(s: EngineScore): number {
    if (s.mate !== undefined) return s.mate > 0 ? 100 : s.mate < 0 ? 0 : 50;
    const cp = Math.max(-1000, Math.min(1000, s.cp ?? 0));
    const chances = 2 / (1 + Math.exp(-0.00368208 * cp)) - 1;
    return 50 + 50 * chances;
  }
</script>

<script lang="ts">
  // Jauge d'évaluation à droite de l'échiquier : la part blanche monte avec
  // l'avantage des Blancs. Elle suit le retournement de l'échiquier (Blancs en
  // bas quand l'échiquier est à l'endroit). Entre deux positions, elle garde la
  // dernière évaluation reçue au lieu de revenir au milieu.
  import type { Color } from "$lib/chess/board";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    /** Évaluation du point de vue des Blancs ; `null` : pas encore d'évaluation pour cette position. */
    score: EngineScore | null;
    orientation: Color;
    /** Texte de l'évaluation, pour l'infobulle et les lecteurs d'écran. */
    label: string;
  };
  let { score, orientation, label }: Props = $props();

  let share = $state(50);
  $effect(() => {
    if (score) share = whiteShare(score);
  });
</script>

<div
  class="gauge"
  class:flipped={orientation === "black"}
  role="meter"
  aria-label={t("notation.gauge.label")}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={Math.round(share)}
  aria-valuetext={label || t("notation.gauge.pending")}
  title={label ? t("notation.gauge.title", { label }) : t("notation.gauge.titlePending")}
>
  <div class="white" style:height="{share}%"></div>
  {#each [1, 2, 3, 4, 5, 6, 7] as i (i)}
    <div class="tick" class:middle={i === 4} style:top="{i * 12.5}%"></div>
  {/each}
</div>

<style>
  /* Couleurs propres à la jauge (pas de jeton du thème) : en thème sombre, le blanc
     est adouci pour ne pas éblouir. */
  .gauge {
    --g-black: #403f3d;
    --g-white: #cfcecb;
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    border-radius: 3px;
    background: var(--g-black);
  }
  :global([data-theme="light"]) .gauge {
    --g-black: #5c5b59;
    --g-white: #ffffff;
  }
  .gauge::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 3px;
    box-shadow: inset 0 0 4px rgb(0 0 0 / 0.55);
    pointer-events: none;
  }
  .white {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    background: var(--g-white);
    transition: height 0.8s ease;
  }
  .flipped .white {
    top: 0;
    bottom: auto;
  }
  .tick {
    position: absolute;
    right: 0;
    left: 0;
    height: 2px;
    margin-top: -1px;
    background: rgb(128 128 128 / 0.5);
    pointer-events: none;
  }
  .tick.middle {
    height: 4px;
    margin-top: -2px;
    background: var(--accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .white {
      transition: none;
    }
  }
</style>
