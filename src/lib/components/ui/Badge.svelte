<script lang="ts">
  import type { Snippet } from "svelte";

  type Props = {
    tone?: "neutral" | "accent" | "success" | "warning" | "danger";
    children: Snippet;
  };

  let { tone = "neutral", children }: Props = $props();
</script>

<span class="badge {tone}">{@render children()}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    height: 18px;
    padding: 0 var(--space-1-5);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    line-height: 1;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .neutral {
    background: var(--bg-active);
    color: var(--text-secondary);
  }
  .accent {
    background: var(--accent-subtle);
    color: var(--accent);
  }
  .success {
    background: var(--success-subtle);
    color: var(--success);
  }
  .warning {
    background: var(--warning-subtle);
    color: var(--warning);
  }
  .danger {
    background: var(--danger-subtle);
    color: var(--danger);
  }
</style>
