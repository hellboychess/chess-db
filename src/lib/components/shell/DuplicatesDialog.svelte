<script lang="ts">
  // Recherche de doublons (menu Fichier de la fenêtre Base). La recherche ne modifie rien ;
  // « Marquer pour la suppression » barre les parties trouvées (suppression réversible,
  // retirées au compactage). La recherche continue si la fenêtre est fermée, comme la maintenance.
  import Button from "$lib/components/ui/Button.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import { findDuplicates, onDuplicatesProgress, setGamesDeleted } from "$lib/api";
  import type { DuplicateScan, IndexProgress } from "$lib/chess/types";
  import { fmt, t } from "$lib/i18n/index.svelte";

  type Props = {
    open?: boolean;
    /** Dossier de la base et nom affiché. */
    base: string;
    name?: string;
    /** Parties marquées ou démarquées : la liste de la fenêtre Base se met à jour. */
    onchanged?: () => void;
  };
  let { open = $bindable(false), base, name = "", onchanged }: Props = $props();

  let scan = $state<DuplicateScan | null>(null);
  let searching = $state(false);
  let progress = $state<IndexProgress | null>(null);
  /** Les parties trouvées sont actuellement marquées (barrées). */
  let markedNow = $state(false);
  let working = $state(false);
  let error = $state("");

  const busy = $derived(searching || working);

  async function search() {
    searching = true;
    error = "";
    scan = null;
    markedNow = false;
    progress = null;
    const stop = await onDuplicatesProgress((p) => {
      if (p.base === base) progress = p.finished ? null : p;
    });
    try {
      scan = await findDuplicates(base);
    } catch (e) {
      error = String(e).replace(/^Error: /, "");
    } finally {
      stop();
      searching = false;
      progress = null;
    }
  }

  async function mark(deleted: boolean) {
    if (!scan) return;
    working = true;
    error = "";
    try {
      await setGamesDeleted(base, scan.marked, deleted);
      markedNow = deleted;
      onchanged?.();
    } catch (e) {
      error = String(e).replace(/^Error: /, "");
    } finally {
      working = false;
    }
  }

  const seconds = (ms: number) => t("dialogs.duration.seconds", { s: fmt(ms / 1000, { maximumFractionDigits: 1 }) });
  const pct = (p: IndexProgress | null) => (p ? p.done / Math.max(1, p.total) : null);
</script>

{#snippet actionButtons()}
  {#if searching}
    <Button disabled>{t("dialogs.duplicates.searching")}</Button>
  {:else if markedNow && scan}
    <Button variant="secondary" onclick={() => mark(false)} disabled={busy}>{t("dialogs.duplicates.cancelMark")}</Button>
  {:else if scan && scan.marked.length > 0}
    <Button variant="primary" onclick={() => mark(true)} disabled={busy}>{t("dialogs.duplicates.mark")}</Button>
    <Button variant="secondary" onclick={search} disabled={busy}>{t("dialogs.duplicates.again")}</Button>
  {:else}
    <Button variant="primary" onclick={search} disabled={busy}>{t("dialogs.duplicates.search")}</Button>
  {/if}
{/snippet}

<Dialog title={t("dialogs.duplicates.title")} bind:open width="36rem" closeVariant="secondary" actions={actionButtons}>
  <div class="duplicates">
    {#if name}
      <p class="hint muted">{t("dialogs.duplicates.base", { name })}</p>
    {/if}

    {#if searching}
      <ProgressBar value={pct(progress)} label={t("dialogs.duplicates.progressLabel")} />
      <p class="hint">
        {t("dialogs.duplicates.progress", { done: fmt(progress?.done ?? 0), total: fmt(progress?.total ?? 0) })}
      </p>
    {:else if scan}
      {#if scan.marked.length === 0}
        <p class="state ok">{t("dialogs.duplicates.none")}</p>
      {:else}
        <p class="state">
          {t("dialogs.duplicates.found", {
            count: scan.marked.length,
            groups: t("dialogs.duplicates.groups", { count: scan.groups }),
            games: fmt(scan.games),
            time: seconds(scan.elapsedMs),
          })}
        </p>
        {#if scan.keptSeveral > 0}
          <p class="hint">{t("dialogs.duplicates.kept", { count: scan.keptSeveral })}</p>
        {/if}
      {/if}

      {#if markedNow}
        <p class="state" role="status">{t("dialogs.duplicates.marked", { count: scan.marked.length })}</p>
      {/if}
    {/if}

    {#if !searching && !scan}
      <p>{t("dialogs.duplicates.explain")}</p>
      <ul class="rules">
        <li>{t("dialogs.duplicates.rule.annotated")}</li>
        <li>{t("dialogs.duplicates.rule.identical")}</li>
        <li>{t("dialogs.duplicates.rule.header")}</li>
      </ul>
      <p class="hint muted">{t("dialogs.duplicates.untouched")}</p>
    {/if}

    {#if error}
      <p class="problem" role="alert">{error}</p>
    {/if}
  </div>
</Dialog>

<style>
  .duplicates {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  p,
  ul {
    margin: 0;
  }
  .rules {
    padding-left: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .hint {
    font-size: var(--text-sm);
  }
  .state {
    font-weight: var(--weight-medium);
  }
  .ok {
    color: var(--success);
  }
  .problem {
    color: var(--warning);
  }
</style>
