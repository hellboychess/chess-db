<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  type Props = HTMLButtonAttributes & {
    variant?: "primary" | "secondary" | "ghost" | "danger";
    compact?: boolean;
    children: Snippet;
  };

  let { variant = "secondary", compact = false, type = "button", children, ...rest }: Props = $props();
</script>

<button {type} class="btn {variant}" class:compact {...rest}>
  {@render children()}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1-5);
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    line-height: 1;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--duration-fast) var(--ease),
      border-color var(--duration-fast) var(--ease),
      color var(--duration-fast) var(--ease);
  }
  .compact {
    height: var(--control-h-sm);
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }

  .primary {
    background: var(--accent-solid);
    color: var(--text-on-accent);
  }
  .primary:hover:not(:disabled) {
    background: var(--accent-solid-hover);
  }

  .secondary {
    background: var(--bg-elevated);
    border-color: var(--border);
    color: var(--text-primary);
  }
  .secondary:hover:not(:disabled) {
    background: var(--bg-hover);
    border-color: var(--border-strong);
  }

  .ghost {
    background: transparent;
    color: var(--text-secondary);
  }
  .ghost:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .danger {
    background: var(--danger-solid);
    color: var(--text-on-accent);
  }
  .danger:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .btn:active:not(:disabled) {
    background-image: linear-gradient(rgb(0 0 0 / 0.08), rgb(0 0 0 / 0.08));
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
