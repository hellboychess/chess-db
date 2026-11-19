<script lang="ts">
  // Recherche de doublons (menu Fichier de la fenêtre Base). La recherche ne modifie rien ;
  // « Marquer pour la suppression » barre les parties trouvées (suppression réversible,
  // retirées au compactage). La recherche continue si la fenêtre est fermée, comme la maintenance.
  import Button from "$lib/components/ui/Button.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import { findDuplicates, onDuplicatesProgress, setGamesDeleted } from "$lib/api";
  import type { DuplicateScan, IndexProgress } from "$lib/chess/types";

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

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const plural = (n: number, word: string) => `${fmt(n)} ${word}${n > 1 ? "s" : ""}`;
  const seconds = (ms: number) => `${(ms / 1000).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} s`;
  const pct = (p: IndexProgress | null) => (p ? p.done / Math.max(1, p.total) : null);
</script>

{#snippet actionButtons()}
  {#if searching}
    <Button disabled>Recherche en cours…</Button>
  {:else if markedNow && scan}
    <Button variant="secondary" onclick={() => mark(false)} disabled={busy}>Annuler le marquage</Button>
  {:else if scan && scan.marked.length > 0}
    <Button variant="primary" onclick={() => mark(true)} disabled={busy}>Marquer pour la suppression</Button>
    <Button variant="secondary" onclick={search} disabled={busy}>Rechercher à nouveau</Button>
  {:else}
    <Button variant="primary" onclick={search} disabled={busy}>Rechercher</Button>
  {/if}
{/snippet}

<Dialog title="Rechercher les doublons" bind:open width="36rem" closeVariant="secondary" actions={actionButtons}>
  <div class="duplicates">
    {#if name}
      <p class="hint muted">Base : « {name} »</p>
    {/if}

    {#if searching}
      <ProgressBar value={pct(progress)} label="Recherche des doublons" />
      <p class="hint">
        Recherche : {fmt(progress?.done ?? 0)} / {fmt(progress?.total ?? 0)} parties
      </p>
    {:else if scan}
      {#if scan.marked.length === 0}
        <p class="state ok">Aucun doublon.</p>
      {:else}
        <p class="state">
          {fmt(scan.marked.length)} partie{scan.marked.length > 1 ? "s" : ""} en double dans {fmt(scan.groups)} groupe{scan.groups > 1 ? "s" : ""}
          (sur {fmt(scan.games)} parties examinées, en {seconds(scan.elapsedMs)}).
        </p>
        {#if scan.keptSeveral > 0}
          <p class="hint">
            {fmt(scan.keptSeveral)} groupe{scan.keptSeveral > 1 ? "s gardent" : " garde"} plusieurs versions annotées différentes.
          </p>
        {/if}
      {/if}

      {#if markedNow}
        <p class="state" role="status">
          {plural(scan.marked.length, "partie")} marquée{scan.marked.length > 1 ? "s" : ""} :
          {scan.marked.length > 1 ? "elles sont barrées" : "elle est barrée"} dans la liste et
          {scan.marked.length > 1 ? "seront retirées" : "sera retirée"} au compactage (Fichier › Maintenance).
        </p>
      {/if}
    {/if}

    {#if !searching && !scan}
      <p>
        Doublons : même ligne principale, mêmes joueurs, même résultat et dates compatibles (« 2020 » va avec
        « 2020.05.17 »). Dans chaque groupe :
      </p>
      <ul class="rules">
        <li>on garde la partie annotée ;</li>
        <li>si plusieurs sont annotées et identiques, une seule est gardée ; si elles diffèrent, toutes sont gardées ;</li>
        <li>sans annotation, on garde l'en-tête le plus complet.</li>
      </ul>
      <p class="hint muted">
        Rien n'est modifié tant que vous ne marquez pas. Les parties déjà supprimées et sans coups sont ignorées.
      </p>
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
