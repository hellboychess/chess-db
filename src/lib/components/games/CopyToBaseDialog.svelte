<script lang="ts">
  // Fenêtre « Copier vers une base » : les parties choisies dans une liste (fenêtre
  // Base, onglet Joueurs, zone Référence d'une partie) sont ajoutées à la fin d'une
  // autre base de la liste, ou d'une nouvelle base créée pour l'occasion. La copie
  // se fait directement de base à base (annotations comprises), sans le presse-papiers.
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { copyGamesTo, createBase, getLibrary } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import type { BaseSummary, GameSelection, PasteReport } from "$lib/chess/types";
  import { fmt, t } from "$lib/i18n/index.svelte";

  type Props = {
    open?: boolean;
    /** Base d'où viennent les parties (elle n'est pas proposée). */
    source: string;
    /** Parties à copier ; `null` : rien à copier. */
    selection: GameSelection | null;
    /** Ce qui est copié, pour le titre : « 12 parties », « la partie », « les 1 250 parties de la position »… */
    what: string;
    /** Copie faite : compte rendu et nom de la base visée. */
    ondone?: (report: PasteReport, targetName: string) => void;
  };
  let { open = $bindable(false), source, selection, what, ondone }: Props = $props();

  const uid = $props.id();
  const NEW = "\u0000nouvelle";

  let bases = $state<BaseSummary[]>([]);
  let target = $state(NEW);
  let newName = $state("");
  let error = $state("");
  let progress = $state("");
  let copying = $state(false);
  let nameInput = $state<HTMLInputElement>();

  // À chaque ouverture : la liste des bases relue, la dernière base visée proposée.
  let lastTarget = "";
  $effect(() => {
    if (!open) return;
    error = "";
    progress = "";
    newName = "";
    getLibrary()
      .then((lib) => {
        bases = lib.bases.filter((b) => !b.missing && b.path !== source);
        target = bases.some((b) => b.path === lastTarget) ? lastTarget : (bases[0]?.path ?? NEW);
      })
      .catch((e) => (error = String(e)));
  });
  $effect(() => {
    if (open && target === NEW) nameInput?.focus();
  });

  async function copy(e?: Event) {
    e?.preventDefault();
    if (!selection || copying) return;
    const creating = target === NEW;
    if (creating && !newName.trim()) {
      error = t("dialogs.newBase.nameRequired");
      nameInput?.focus();
      return;
    }
    copying = true;
    error = "";
    try {
      const dest = creating ? await createBase(newName.trim()) : bases.find((b) => b.path === target)!;
      progress = t("dialogs.copy.copying");
      const report = await copyGamesTo(
        source,
        selection,
        dest.path,
        (p) => {
          if (!p.finished && p.total > 2000)
            progress = t("dialogs.copy.percent", { percent: Math.floor((p.done * 100) / Math.max(1, p.total)) });
        },
        settings.autoIndex,
      );
      lastTarget = dest.path;
      open = false;
      ondone?.(report, dest.name);
    } catch (err) {
      error = String(err);
    } finally {
      copying = false;
      progress = "";
    }
  }
</script>

<Dialog title={t("dialogs.copy.title")} bind:open width="30rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <form id="{uid}-form" class="form" onsubmit={copy}>
    <p class="what">{t("dialogs.copy.what", { what })}</p>
    <div class="choices" role="radiogroup" aria-label={t("dialogs.copy.targets")}>
      {#each bases as b (b.path)}
        <label class="choice">
          <input type="radio" name="{uid}-target" value={b.path} bind:group={target} />
          <span class="name">{b.name}</span>
          <span class="count tabular">{b.games ? t("common.games", { count: b.games }) : t("dialogs.copy.empty")}</span>
        </label>
      {/each}
      <label class="choice">
        <input type="radio" name="{uid}-target" value={NEW} bind:group={target} />
        <span class="name">{t("dialogs.newBase.option")}</span>
      </label>
    </div>
    {#if target === NEW}
      <input
        class="new-name"
        type="text"
        bind:this={nameInput}
        bind:value={newName}
        placeholder={t("dialogs.newBase.placeholder")}
        aria-label={t("dialogs.newBase.placeholder")}
        spellcheck="false"
        maxlength="100"
      />
    {/if}
    <p class="hint">{t("dialogs.copy.keepsAnnotations")}</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if progress}<p class="hint" aria-live="polite">{progress}</p>{/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="{uid}-form" disabled={copying || !selection}>{t("common.copy")}</Button>
  {/snippet}
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .what {
    margin: 0;
  }
  .choices {
    display: flex;
    flex-direction: column;
    max-height: 16rem;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1-5) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    cursor: pointer;
  }
  .choice:last-child {
    border-bottom: 0;
  }
  .choice:hover {
    background: var(--bg-hover);
  }
  .choice:has(input:checked) {
    background: var(--bg-selected);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .new-name {
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-size: var(--text-sm);
  }
</style>
