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
  import { fmt, t, type PlainKey } from "$lib/i18n/index.svelte";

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

  const nGames = (n: number) => t("common.games", { count: n });
  const pct = (p: { done: number; total: number } | null) => (p ? p.done / Math.max(1, p.total) : null);
  function size(bytes: number) {
    if (bytes >= 1e9) return t("dialogs.size.go", { n: fmt(bytes / 1e9, { maximumFractionDigits: 2 }) });
    if (bytes < 1e6) return t("dialogs.size.ko", { n: fmt(Math.max(1, Math.round(bytes / 1e3))) });
    return t("dialogs.size.mo", { n: fmt(Math.round(bytes / 1e6)) });
  }
  const date = (ms: number) => fmt(new Date(ms), { dateStyle: "long", timeStyle: "short" });
  const seconds = (ms: number) => t("dialogs.duration.seconds", { s: fmt(ms / 1000, { maximumFractionDigits: 1 }) });
  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
  const STEPS: Record<string, PlainKey> = {
    backup: "dialogs.maintenance.step.backup",
    copy: "dialogs.maintenance.step.copy",
    index: "dialogs.maintenance.step.index",
    restore: "dialogs.maintenance.step.restore",
  };
  const busy = $derived(task !== null || building !== null || step !== null);
  const nothingToCompact = $derived(!!estimate && estimate.deleted === 0 && estimate.reclaimable === 0);
</script>

{#snippet stepProgress()}
  {#if step}
    <ProgressBar value={pct(step)} label={t(STEPS[step.step] ?? "dialogs.maintenance.work")} />
    <p class="hint">
      {t("dialogs.maintenance.step.progress", { step: t(STEPS[step.step] ?? "dialogs.maintenance.work"), percent: Math.floor((pct(step) ?? 0) * 100) })}
    </p>
  {:else}
    <ProgressBar value={null} label={t("dialogs.maintenance.work")} />
  {/if}
{/snippet}

<Dialog title={name ? t("dialogs.maintenance.titleNamed", { name }) : t("dialogs.maintenance.title")} bind:open width="38rem">
  <div class="maintenance">
    <section aria-labelledby="mt-index">
      <h3 id="mt-index">{t("dialogs.maintenance.index.title")}</h3>
      <p class="hint muted">{t("dialogs.maintenance.index.hint")}</p>
      {#if statusError}
        <p class="problem">{statusError}</p>
      {:else if status}
        <p class="state" class:ok={status.upToDate} class:stale={!status.upToDate}>
          {#if status.upToDate}
            {t("dialogs.maintenance.index.upToDate")}
          {:else if status.present}
            {t("dialogs.maintenance.index.stale", { reason: status.reason ?? "" })}
          {:else}
            {t("dialogs.maintenance.index.absent", { reason: status.reason ?? "" })}
          {/if}
        </p>
        {#if status.present}
          <dl class="figures tabular">
            <dt>{t("dialogs.maintenance.index.covered")}</dt>
            <dd>{fmt(status.games)}</dd>
            <dt>{t("dialogs.maintenance.index.depth")}</dt>
            <dd>{t("dialogs.maintenance.index.depthValue", { depth: status.depth })}</dd>
            <dt>{t("dialogs.maintenance.index.positions")}</dt>
            <dd>{t("dialogs.maintenance.index.positionsValue", { entries: fmt(status.entries), groups: fmt(status.groups) })}</dd>
            <dt>{t("dialogs.maintenance.index.size")}</dt>
            <dd>{size(status.size)}</dd>
            {#if status.builtAt}
              <dt>{t("dialogs.maintenance.index.builtAt")}</dt>
              <dd>{date(status.builtAt)}</dd>
            {/if}
          </dl>
        {/if}
      {/if}
      {#if building || task === "build"}
        <ProgressBar value={pct(building)} label={t("dialogs.maintenance.index.building")} />
        <p class="hint">
          {t("dialogs.maintenance.index.buildingPercent", { percent: building ? Math.floor((pct(building) ?? 0) * 100) : 0 })}
        </p>
      {/if}
      <div class="buttons">
        <Button onclick={rebuild} disabled={busy}>
          {status?.present ? t("dialogs.maintenance.index.rebuild") : t("dialogs.maintenance.index.build")}
        </Button>
        {#if status?.present}
          <Button variant={confirmDelete ? "danger" : "secondary"} onclick={remove} disabled={busy}>
            {confirmDelete ? t("dialogs.maintenance.index.confirmDelete") : t("dialogs.maintenance.index.delete")}
          </Button>
        {/if}
      </div>
      {#if confirmDelete}
        <p class="hint">{t("dialogs.maintenance.index.deleteHint")}</p>
      {/if}
    </section>

    <section aria-labelledby="mt-verify">
      <h3 id="mt-verify">{t("dialogs.maintenance.verify.title")}</h3>
      <p class="hint muted">{t("dialogs.maintenance.verify.hint")}</p>
      {#if task === "verify"}
        <ProgressBar value={pct(progress)} label={t("dialogs.maintenance.verify.progressLabel")} />
        <p class="hint">
          {t("dialogs.maintenance.verify.progress", { percent: Math.floor((pct(progress) ?? 0) * 100) })}
        </p>
      {/if}
      <div class="buttons">
        <Button onclick={verify} disabled={busy}>{t("dialogs.maintenance.verify.button")}</Button>
      </div>
      {#if report}
        <div class="report" role="status">
          {#if report.gamesWithProblems === 0}
            <p class="ok">
              {t("dialogs.maintenance.verify.ok", { games: fmt(report.games), time: seconds(report.elapsedMs) })}
            </p>
          {:else}
            <p class="problem">
              {t("dialogs.maintenance.verify.problems", {
                count: report.gamesWithProblems,
                games: fmt(report.games),
                time: seconds(report.elapsedMs),
              })}
            </p>
            <ul class="samples">
              {#each report.samples as s (s)}<li>{s}</li>{/each}
            </ul>
            {#if report.gamesWithProblems > report.samples.length}
              <p class="hint muted">{t("dialogs.maintenance.verify.onlyFirst", { n: report.samples.length })}</p>
            {/if}
          {/if}
          <p class:ok={report.indexProblems === 0 && report.indexChecked > 0} class:problem={report.indexProblems > 0}>
            {report.indexNote}
          </p>
        </div>
      {/if}
    </section>

    <section aria-labelledby="mt-compact">
      <h3 id="mt-compact">{t("dialogs.maintenance.compact.title")}</h3>
      <p class="hint muted">{t("dialogs.maintenance.compact.hint")}</p>
      {#if estimate}
        <p class="state">
          {#if nothingToCompact}
            {t("dialogs.maintenance.compact.nothing")}
          {:else if estimate.deleted > 0}
            {t("dialogs.maintenance.compact.deleted", { count: estimate.deleted, games: fmt(estimate.games), size: size(estimate.reclaimable) })}
          {:else}
            {t("dialogs.maintenance.compact.oldVersions", { size: size(estimate.reclaimable) })}
          {/if}
        </p>
      {/if}
      <label class="check">
        <input type="checkbox" bind:checked={backupFirst} disabled={busy} />
        {t("dialogs.maintenance.compact.backupFirst")}
      </label>
      {#if confirmCompact}
        <p class="warning" role="alert">
          {t("dialogs.maintenance.compact.definitive")}
          {#if !backupFirst}{t("dialogs.maintenance.compact.noBackup")}{/if}
        </p>
      {/if}
      {#if task === "compact"}
        {@render stepProgress()}
      {/if}
      <div class="buttons">
        <Button variant={confirmCompact ? "danger" : "secondary"} onclick={compact} disabled={busy || nothingToCompact}>
          {confirmCompact ? t("dialogs.maintenance.compact.confirm") : t("dialogs.maintenance.compact.button")}
        </Button>
        {#if confirmCompact && !busy}
          <Button variant="secondary" onclick={() => (confirmCompact = false)}>{t("common.cancel")}</Button>
        {/if}
      </div>
      {#if compacted}
        <div class="report" role="status">
          <p class="ok">
            {t("dialogs.maintenance.compact.done", {
              time: seconds(compacted.report.elapsedMs),
              gamesBefore: fmt(compacted.report.gamesBefore),
              gamesAfter: fmt(compacted.report.gamesAfter),
              sizeBefore: size(compacted.report.bytesBefore),
              sizeAfter: size(compacted.report.bytesAfter),
            })}
          </p>
          {#if compacted.backup}
            <p class="hint muted path" title={compacted.backup}>
              {t("dialogs.maintenance.compact.backupBefore", { file: fileName(compacted.backup) })}
            </p>
          {/if}
        </div>
      {/if}
    </section>

    <section aria-labelledby="mt-backup">
      <h3 id="mt-backup">{t("dialogs.maintenance.backup.title")}</h3>
      <p class="hint muted">{t("dialogs.maintenance.backup.hint")}</p>
      {#if task === "backup" || task === "restore"}
        {@render stepProgress()}
      {/if}
      <div class="buttons">
        <Button onclick={backup} disabled={busy}>{t("dialogs.maintenance.backup.make")}</Button>
        <Button variant="secondary" onclick={chooseRestore} disabled={busy}>{t("dialogs.maintenance.backup.restore")}</Button>
      </div>
      {#if restoreHeader && task !== "restore"}
        <div class="confirm" role="alert">
          <p>
            {t("dialogs.maintenance.backup.restoreQuestion", {
              name,
              games: nGames(games),
              backupName: restoreHeader.name,
              date: date(restoreHeader.createdMs),
              backupGames: nGames(restoreHeader.games),
            })}
          </p>
          <p class="warning">{t("dialogs.maintenance.backup.lost")}</p>
          <div class="buttons">
            <Button variant="danger" onclick={restore} disabled={busy}>{t("dialogs.maintenance.backup.replace")}</Button>
            <Button variant="secondary" onclick={() => (restoreHeader = null)}>{t("common.cancel")}</Button>
          </div>
        </div>
      {/if}
      {#if saved}
        <p class="ok report path" role="status" title={saved.path}>
          {t("dialogs.maintenance.backup.saved", { file: fileName(saved.path), size: size(saved.info.size) })}
        </p>
      {/if}
      {#if restored}
        <p class="ok report" role="status">
          {t("dialogs.maintenance.backup.restored", { date: date(restored.createdMs), games: nGames(restored.games) })}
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
