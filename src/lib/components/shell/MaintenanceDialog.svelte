<script lang="ts">
  // Maintenance d'une base (menu Fichier de la fenêtre Base) : état de l'index des
  // positions, reconstruction ou suppression, et vérification de toutes les parties.
  // Les travaux continuent si la fenêtre est fermée ; la barre d'état en suit l'avancement.
  import Button from "$lib/components/ui/Button.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import { deletePositionIndex, getIndexStatus, onIndexProgress, rebuildPositionIndex, verifyBase } from "$lib/api";
  import type { IndexProgress, IndexStatus, VerifyReport } from "$lib/chess/types";

  type Props = {
    open?: boolean;
    /** Dossier de la base et nom affiché. */
    base: string;
    name?: string;
    /** L'index a été construit ou supprimé : la fenêtre Base se met à jour. */
    onchanged?: () => void;
  };
  let { open = $bindable(false), base, name = "", onchanged }: Props = $props();

  let status = $state<IndexStatus | null>(null);
  let statusError = $state("");
  let task = $state<"build" | "delete" | "verify" | null>(null);
  let progress = $state<IndexProgress | null>(null);
  let taskError = $state("");
  let report = $state<VerifyReport | null>(null);
  let confirmDelete = $state(false);

  async function refresh() {
    try {
      status = await getIndexStatus(base);
      statusError = "";
    } catch (e) {
      statusError = String(e);
    }
  }

  $effect(() => {
    if (open && base) {
      confirmDelete = false;
      refresh();
    }
  });

  // Avancement d'une construction lancée d'ici ou d'ailleurs (import, ouverture de la base).
  let building = $state<IndexProgress | null>(null);
  $effect(() => {
    const stop = onIndexProgress((p) => {
      if (p.base !== base) return;
      building = p.finished ? null : p;
      if (p.finished && open) refresh();
    });
    return () => void stop.then((f) => f());
  });

  async function run(kind: "build" | "delete" | "verify", work: () => Promise<void>) {
    task = kind;
    taskError = "";
    progress = null;
    try {
      await work();
    } catch (e) {
      taskError = String(e);
    } finally {
      task = null;
      progress = null;
      confirmDelete = false;
      await refresh();
    }
  }

  const rebuild = () =>
    run("build", async () => {
      await rebuildPositionIndex(base);
      onchanged?.();
    });

  function remove() {
    if (!confirmDelete) {
      confirmDelete = true;
      return;
    }
    run("delete", async () => {
      await deletePositionIndex(base);
      onchanged?.();
    });
  }

  const verify = () =>
    run("verify", async () => {
      report = null;
      report = await verifyBase(base, (p) => (progress = p.finished ? null : p));
    });

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const pct = (p: IndexProgress | null) => (p ? p.done / Math.max(1, p.total) : null);
  function size(bytes: number) {
    if (bytes >= 1e9) return `${(bytes / 1e9).toLocaleString("fr-FR", { maximumFractionDigits: 2 })} Go`;
    return `${Math.round(bytes / 1e6).toLocaleString("fr-FR")} Mo`;
  }
  const date = (ms: number) =>
    new Date(ms).toLocaleString("fr-FR", { dateStyle: "long", timeStyle: "short" });
  const seconds = (ms: number) => `${(ms / 1000).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} s`;
  const busy = $derived(task !== null || building !== null);
</script>

<Dialog title={name ? `Maintenance de « ${name} »` : "Maintenance de la base"} bind:open width="38rem">
  <div class="maintenance">
    <section aria-labelledby="mt-index">
      <h3 id="mt-index">Index des positions</h3>
      <p class="hint muted">
        Il sert à la recherche de position et aux noms d'ouvertures. Il se reconstruit après chaque import (sauf si
        c'est désactivé dans les Paramètres).
      </p>
      {#if statusError}
        <p class="problem">{statusError}</p>
      {:else if status}
        <p class="state" class:ok={status.upToDate} class:stale={!status.upToDate}>
          {#if status.upToDate}
            À jour.
          {:else}
            {status.present ? "Pas à jour" : "Absent"} : {status.reason}
          {/if}
        </p>
        {#if status.present}
          <dl class="figures tabular">
            <dt>Parties couvertes</dt>
            <dd>{fmt(status.games)}</dd>
            <dt>Profondeur</dt>
            <dd>{status.depth} premiers demi-coups</dd>
            <dt>Positions notées</dt>
            <dd>{fmt(status.entries)} ({fmt(status.groups)} distinctes)</dd>
            <dt>Place occupée</dt>
            <dd>{size(status.size)}</dd>
            {#if status.builtAt}
              <dt>Construit le</dt>
              <dd>{date(status.builtAt)}</dd>
            {/if}
          </dl>
        {/if}
      {/if}
      {#if building || task === "build"}
        <ProgressBar value={pct(building)} label="Construction de l'index" />
        <p class="hint">Construction de l'index : {building ? Math.floor((pct(building) ?? 0) * 100) : 0} %</p>
      {/if}
      <div class="buttons">
        <Button onclick={rebuild} disabled={busy}>
          {status?.present ? "Reconstruire l'index" : "Construire l'index"}
        </Button>
        {#if status?.present}
          <Button variant={confirmDelete ? "danger" : "secondary"} onclick={remove} disabled={busy}>
            {confirmDelete ? "Confirmer la suppression" : "Supprimer l'index"}
          </Button>
        {/if}
      </div>
      {#if confirmDelete}
        <p class="hint">
          L'index sera reconstruit à la prochaine ouverture de la base (si la construction automatique est activée) ou
          à la première recherche de position.
        </p>
      {/if}
    </section>

    <section aria-labelledby="mt-verify">
      <h3 id="mt-verify">Vérification</h3>
      <p class="hint muted">
        Relit toutes les parties (fichiers, noms, position de départ, chaque coup), puis contrôle l'index des
        positions sur un échantillon de parties. Environ 5 secondes par million de parties ; la liste reste
        consultable pendant ce temps.
      </p>
      {#if task === "verify"}
        <ProgressBar value={pct(progress)} label="Vérification" />
        <p class="hint">Vérification : {Math.floor((pct(progress) ?? 0) * 100)} %</p>
      {/if}
      <div class="buttons">
        <Button onclick={verify} disabled={busy}>Vérifier la base</Button>
      </div>
      {#if report}
        <div class="report" role="status">
          {#if report.gamesWithProblems === 0}
            <p class="ok">Aucune anomalie sur {fmt(report.games)} parties ({seconds(report.elapsedMs)}).</p>
          {:else}
            <p class="problem">
              {fmt(report.gamesWithProblems)} partie{report.gamesWithProblems > 1 ? "s" : ""} sur {fmt(report.games)} présentent
              une anomalie ({seconds(report.elapsedMs)}). Réimportez-les depuis leur fichier PGN si besoin.
            </p>
            <ul class="samples">
              {#each report.samples as s (s)}<li>{s}</li>{/each}
            </ul>
            {#if report.gamesWithProblems > report.samples.length}
              <p class="hint muted">Seules les {report.samples.length} premières sont listées.</p>
            {/if}
          {/if}
          <p class:ok={report.indexProblems === 0 && report.indexChecked > 0} class:problem={report.indexProblems > 0}>
            {report.indexNote}
          </p>
        </div>
      {/if}
    </section>

    {#if taskError}
      <p class="problem" role="alert">{taskError}</p>
    {/if}
  </div>
</Dialog>

<style>
  .maintenance {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  section + section {
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
  }
  h3 {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }
  .hint {
    margin: 0;
    font-size: var(--text-sm);
  }
  .state {
    margin: 0;
    font-weight: var(--weight-medium);
  }
  .ok {
    color: var(--success);
  }
  .stale,
  .problem {
    color: var(--warning);
  }
  .figures {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-1) var(--space-4);
    margin: 0;
    font-size: var(--text-sm);
  }
  .figures dt {
    color: var(--text-secondary);
  }
  .figures dd {
    margin: 0;
  }
  .buttons {
    display: flex;
    gap: var(--space-2);
  }
  .report {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
    font-size: var(--text-sm);
  }
  .report p {
    margin: 0;
  }
  .samples {
    max-height: 9rem;
    margin: 0;
    padding-left: var(--space-5);
    overflow-y: auto;
    color: var(--text-secondary);
  }
</style>
