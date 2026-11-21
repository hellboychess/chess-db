<script lang="ts">
  // Boîte de dialogue modale : titre, contenu, bouton Fermer. Échap ou un clic
  // sur le fond la ferment.
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    title: string;
    open?: boolean;
    width?: string;
    children: Snippet;
    /** Boutons supplémentaires, avant « Fermer » (ordre Windows : OK puis Annuler). */
    actions?: Snippet;
    closeLabel?: string;
    closeVariant?: "primary" | "secondary";
  };
  let {
    title,
    open = $bindable(false),
    width = "30rem",
    children,
    actions,
    closeLabel,
    closeVariant = "primary",
  }: Props = $props();

  const uid = $props.id();
  let dialog: HTMLDialogElement;

  $effect(() => {
    if (open && !dialog.open) dialog.showModal();
    else if (!open && dialog.open) dialog.close();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  aria-labelledby="{uid}-title"
  style:--dialog-w={width}
  onclose={() => (open = false)}
  onclick={(e) => e.target === dialog && dialog.close()}
>
  <div class="inner">
    <h2 id="{uid}-title">{title}</h2>
    <div class="body">{@render children()}</div>
    <div class="actions">
      {@render actions?.()}
      <Button variant={closeVariant} onclick={() => dialog.close()}>{closeLabel ?? t("common.close")}</Button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: min(var(--dialog-w), calc(100vw - 2 * var(--space-4)));
    max-height: calc(100vh - 2 * var(--space-6));
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: var(--shadow-lg);
  }
  dialog::backdrop {
    background: var(--overlay);
  }
  .inner {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6);
  }
  h2 {
    font-size: var(--text-lg);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>
