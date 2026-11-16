<script lang="ts">
  type Props = {
    /** Avancement entre 0 et 1 ; `null` pour une progression indéterminée. */
    value: number | null;
    label: string;
  };

  let { value, label }: Props = $props();
  let pct = $derived(value === null ? null : Math.round(Math.min(1, Math.max(0, value)) * 100));
</script>

<div
  class="track"
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={pct ?? undefined}
>
  {#if pct === null}
    <div class="fill indeterminate"></div>
  {:else}
    <div class="fill" style:width="{pct}%"></div>
  {/if}
</div>

<style>
  .track {
    position: relative;
    height: 6px;
    overflow: hidden;
    border-radius: var(--radius-full);
    background: var(--bg-active);
  }
  .fill {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width var(--duration) var(--ease);
  }
  .indeterminate {
    position: absolute;
    width: 35%;
    animation: slide 1.2s var(--ease) infinite;
  }
  @keyframes slide {
    from {
      left: -35%;
    }
    to {
      left: 100%;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .indeterminate {
      animation: none;
      left: 0;
      width: 100%;
      opacity: 0.5;
    }
  }
</style>
