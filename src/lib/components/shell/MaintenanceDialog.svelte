<script lang="ts">
  // Maintenance d'une base (menu Fichier de la fenêtre Base) : état de l'index des
  // positions, reconstruction ou suppression, vérification de toutes les parties,
  // compactage, copie de sauvegarde et restauration.
  // Les travaux continuent si la fenêtre est fermée ; la barre d'état en suit l'avancement.
  import Button from "$lib/components/ui/Button.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import {
    backupBase,
    backupInfo,
    compactBase,
    compactEstimate,
    deletePositionIndex,
    getIndexStatus,
    onIndexProgress,
    onMaintenanceProgress,
    pickBackupFile,
    pickBackupSaveFile,
    rebuildPositionIndex,
    restoreBackup,
    suggestedBackupPath,
    verifyBase,
  } from "$lib/api";
  import type {
    BackupInfo,
    CompactEstimate,
    CompactReport,
    IndexProgress,
    IndexStatus,
    MaintenanceProgress,
    VerifyReport,
  } from "$lib/chess/types";

  type Props = {
    open?: boolean;
    /** Dossier de la base et nom affiché. */
    base: string;
    name?: string;
    /** Nombre de parties de la base (question avant restauration). */
    games?: number;
    /** L'index a été construit ou supprimé, la base compactée ou restaurée : la fenêtre Base se met à jour. */
    onchanged?: () => void;
  };
  let { open = $bindable(false), base, name = "", games = 0, onchanged }: Props = $props();

  type Task = "build" | "delete" | "verify" | "compact" | "backup" | "restore";
  let status = $state<IndexStatus | null>(null);
  let statusError = $state("");
  let task = $state<Task | null>(null);
  let progress = $state<IndexProgress | null>(null);
  let taskError = $state("");
  let report = $state<VerifyReport | null>(null);
  let confirmDelete = $state(false);

  // Compactage, copie de sauvegarde et restauration.
  let estimate = $state<CompactEstimate | null>(null);
  let backupFirst = $state(true);
  let confirmCompact = $state(false);
  let compacted = $state<{ report: CompactReport; backup: string | null } | null>(null);
  let saved = $state<{ path: string; info: BackupInfo } | null>(null);
  let restoreFile = $state("");
  let restoreHeader = $state<BackupInfo | null>(null);
  let restored = $state<BackupInfo | null>(null);
  /** Avancement d'un compactage, d'une copie ou d'une restauration de cette base. */
  let step = $state<MaintenanceProgress | null>(null);

  async function refresh() {
    try {
      status = await getIndexStatus(base);
      statusError = "";
    } catch (e) {
      statusError = String(e);
    }
    try {
      estimate = await compactEstimate(base);
    } catch {
      estimate = null;
    }
  }

  $effect(() => {
    if (open && base) {
      confirmDelete = false;
      confirmCompact = false;
      restoreHeader = null;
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
  // Compactage ou copie de sauvegarde lancés d'ici ou du menu Fichier ; restauration d'ici.
  $effect(() => {
    const stop = onMaintenanceProgress((p) => {
      if (p.key !== base && p.key !== restoreFile) return;
      step = p.finished ? null : p;
    });
    return () => void stop.then((f) => f());
  });

  async function run(kind: Task, work: () => Promise<void>) {
    task = kind;
    taskError = "";
    progress = null;
    try {
      await work();
    } catch (e) {
      taskError = String(e).replace(/^Error: /, "");
    } finally {
      task = null;
      progress = null;
      step = null;
      confirmDelete = false;
      confirmCompact = false;
      restoreHeader = null;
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

  function compact() {
    if (!confirmCompact) {
      confirmCompact = true;
      return;
    }
    run("compact", async () => {
      compacted = null;
      const backup = backupFirst ? await suggestedBackupPath(name || "Base") : null;
      const r = await compactBase(base, backup);
      compacted = { report: r, backup };
      onchanged?.();
    });
  }

  async function backup() {
    const path = await pickBackupSaveFile(await suggestedBackupPath(name || "Base"));
    if (!path) return;
    run("backup", async () => {
      saved = null;
      saved = { path, info: await backupBase(base, path) };
    });
  }

  async function chooseRestore() {
    taskError = "";
    const path = await pickBackupFile();
    if (!path) return;
    try {
      restoreHeader = await backupInfo(path);
      restoreFile = path;
      restored = null;
    } catch (e) {
      taskError = String(e).replace(/^Error: /, "");
    }
  }

  const restore = () =>
    run("restore", async () => {
      const info = restoreHeader;
      await restoreBackup(restoreFile, base);
      restored = info;
      onchanged?.();
    });

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const plural = (n: number, word: string) => `${fmt(n)} ${word}${n > 1 ? "s" : ""}`;
  const pct = (p: { done: number; total: number } | null) => (p ? p.done / Math.max(1, p.total) : null);
  function size(bytes: number) {
    if (bytes >= 1e9) return `${(bytes / 1e9).toLocaleString("fr-FR", { maximumFractionDigits: 2 })} Go`;
    if (bytes < 1e6) return `${Math.max(1, Math.round(bytes / 1e3)).toLocaleString("fr-FR")} Ko`;
    return `${Math.round(bytes / 1e6).toLocaleString("fr-FR")} Mo`;
  }
  const date = (ms: number) =>
    new Date(ms).toLocaleString("fr-FR", { dateStyle: "long", timeStyle: "short" });
  const seconds = (ms: number) => `${(ms / 1000).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} s`;
  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
  const STEPS: Record<string, string> = {
    backup: "Copie de sauvegarde",
    copy: "Recopie des parties",
    index: "Index des positions",
    restore: "Lecture de la copie",
  };
  const busy = $derived(task !== null || building !== null || step !== null);
  const nothingToCompact = $derived(!!estimate && estimate.deleted === 0 && estimate.reclaimable === 0);
</script>

{#snippet stepProgress()}
  {#if step}
    <ProgressBar value={pct(step)} label={STEPS[step.step] ?? "Travail en cours"} />
    <p class="hint">{STEPS[step.step] ?? "Travail en cours"} : {Math.floor((pct(step) ?? 0) * 100)} %</p>
  {:else}
    <ProgressBar value={null} label="Travail en cours" />
  {/if}
{/snippet}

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

    <section aria-labelledby="mt-compact">
      <h3 id="mt-compact">Compactage</h3>
      <p class="hint muted">
        Réécrit la base sans les parties supprimées (barrées) ni les anciennes versions des parties enregistrées, puis
        reconstruit l'index des positions. Les parties qui suivent une partie supprimée changent de numéro.
      </p>
      {#if estimate}
        <p class="state">
          {#if nothingToCompact}
            Rien à retirer : la base est déjà compacte.
          {:else if estimate.deleted > 0}
            {fmt(estimate.deleted)} partie{estimate.deleted > 1 ? "s" : ""} supprimée{estimate.deleted > 1 ? "s" : ""} à retirer sur {fmt(estimate.games)}, environ {size(estimate.reclaimable)} à
            récupérer.
          {:else}
            Aucune partie supprimée ; environ {size(estimate.reclaimable)} pris par d'anciennes versions de parties enregistrées.
          {/if}
        </p>
      {/if}
      <label class="check">
        <input type="checkbox" bind:checked={backupFirst} disabled={busy} />
        Faire d'abord une copie de sauvegarde (dossier Sauvegardes, à côté de Mes bases)
      </label>
      {#if confirmCompact}
        <p class="warning" role="alert">
          C'est définitif : les parties supprimées ne pourront plus être rétablies.
          {#if !backupFirst}Aucune copie de sauvegarde ne sera faite.{/if}
        </p>
      {/if}
      {#if task === "compact"}
        {@render stepProgress()}
      {/if}
      <div class="buttons">
        <Button variant={confirmCompact ? "danger" : "secondary"} onclick={compact} disabled={busy || nothingToCompact}>
          {confirmCompact ? "Confirmer le compactage" : "Compacter la base…"}
        </Button>
        {#if confirmCompact && !busy}
          <Button variant="secondary" onclick={() => (confirmCompact = false)}>Annuler</Button>
        {/if}
      </div>
      {#if compacted}
        <div class="report" role="status">
          <p class="ok">
            Base compactée en {seconds(compacted.report.elapsedMs)} : {fmt(compacted.report.gamesBefore)} → {fmt(
              compacted.report.gamesAfter,
            )} parties, {size(compacted.report.bytesBefore)} → {size(compacted.report.bytesAfter)} (index des positions compris).
          </p>
          {#if compacted.backup}
            <p class="hint muted path" title={compacted.backup}>Copie de sauvegarde d'avant : {fileName(compacted.backup)}</p>
          {/if}
        </div>
      {/if}
    </section>

    <section aria-labelledby="mt-backup">
      <h3 id="mt-backup">Copie de sauvegarde</h3>
      <p class="hint muted">
        Un seul fichier daté avec toutes les parties, leurs commentaires et variantes. L'index des positions n'y est pas :
        il se reconstruit après une restauration.
      </p>
      {#if task === "backup" || task === "restore"}
        {@render stepProgress()}
      {/if}
      <div class="buttons">
        <Button onclick={backup} disabled={busy}>Faire une copie de sauvegarde…</Button>
        <Button variant="secondary" onclick={chooseRestore} disabled={busy}>Restaurer une copie…</Button>
      </div>
      {#if restoreHeader && task !== "restore"}
        <div class="confirm" role="alert">
          <p>
            Remplacer le contenu de « {name} » ({plural(games, "partie")}) par la copie de « {restoreHeader.name} » du
            {date(restoreHeader.createdMs)} ({plural(restoreHeader.games, "partie")}) ?
          </p>
          <p class="warning">Ce qui a été fait dans la base depuis cette copie sera perdu.</p>
          <div class="buttons">
            <Button variant="danger" onclick={restore} disabled={busy}>Remplacer par la copie</Button>
            <Button variant="secondary" onclick={() => (restoreHeader = null)}>Annuler</Button>
          </div>
        </div>
      {/if}
      {#if saved}
        <p class="ok report path" role="status" title={saved.path}>
          Copie enregistrée : {fileName(saved.path)} ({size(saved.info.size)}).
        </p>
      {/if}
      {#if restored}
        <p class="ok report" role="status">
          Base restaurée depuis la copie du {date(restored.createdMs)} ({plural(restored.games, "partie")}).
        </p>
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
  .problem,
  .warning {
    color: var(--warning);
  }
  .warning {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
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
  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }
  .check input {
    margin: 0;
    accent-color: var(--accent-solid);
  }
  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    font-size: var(--text-sm);
  }
  .confirm p {
    margin: 0;
  }
  .report {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
    margin: 0;
    font-size: var(--text-sm);
  }
  .report p {
    margin: 0;
  }
  .path {
    overflow-wrap: anywhere;
  }
  .samples {
    max-height: 9rem;
    margin: 0;
    padding-left: var(--space-5);
    overflow-y: auto;
    color: var(--text-secondary);
  }
</style>
