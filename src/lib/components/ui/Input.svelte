<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";

  type Props = Omit<HTMLInputAttributes, "value"> & {
    value?: string;
    compact?: boolean;
  };

  let { value = $bindable(""), compact = false, type = "text", ...rest }: Props = $props();
</script>

<input {type} class="input" class:compact bind:value {...rest} />

<style>
  .input {
    height: var(--control-h);
    min-width: 0;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-sm);
    transition: border-color var(--duration-fast) var(--ease);
  }
  .compact {
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }
  .input::placeholder {
    color: var(--text-muted);
  }
  .input:hover:not(:disabled) {
    border-color: var(--text-muted);
  }
  .input:focus-visible {
    border-color: var(--focus-ring);
    outline: 1px solid var(--focus-ring);
    outline-offset: 0;
  }
  .input:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
