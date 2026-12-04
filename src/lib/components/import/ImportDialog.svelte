<script lang="ts">
  // Import d'un fichier PGN : choix du fichier, progression, puis bilan.
  // La boîte est modale pendant l'import : le backend refuse les autres
  // commandes tant qu'il écrit dans la base.
  import { importPgn, onIndexProgress, pickPgnFile } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import type { ImportProgress, ImportReport, IndexProgress } from "$lib/chess/types";
  import { fmt, t, tParts } from "$lib/i18n/index.svelte";

  type Props = {
    /** Appelé dès que l'import est terminé (même partiellement) : la base a changé. */
    onimported?: (report: ImportReport) => void;
    /** Tâche en cours, pour la barre d'état (« Import de x.pgn : 42 % »), vide sinon. */
    status?: string;
  };
  let { onimported, status = $bindable("") }: Props = $props();

  type Phase =
    | { kind: "idle" }
    | { kind: "running"; file: string; progress: ImportProgress | null }
    | { kind: "done"; file: string; report: ImportReport }
    | { kind: "failed"; file: string; error: string };

  let phase = $state<Phase>({ kind: "idle" });
  let dialog: HTMLDialogElement;

  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
  const count = (n: number) => fmt(Math.round(n));
  function duration(ms: number) {
    const s = Math.round(ms / 1000);
    return s < 60
      ? t("dialogs.duration.seconds", { s })
      : t("dialogs.duration.minutes", { m: Math.floor(s / 60), s: String(s % 60).padStart(2, "0") });
  }

  let target = $state({ base: "", name: "" });

  // Après l'import, l'index des positions est reconstruit : son avancement s'affiche ici.
  let indexing = $state<IndexProgress | null>(null);
  $effect(() => {
    const stop = onIndexProgress((p) => {
      if (phase.kind === "running" && p.base === target.base) indexing = p.finished ? null : p;
    });
    return () => void stop.then((f) => f());
  });

  /**
   * Demande un fichier puis l'importe dans la base `base` (nommée `name` dans
   * les messages). Sans effet si un import est déjà en cours.
   */
  export async function start(base: string, name = "", given: string | null = null) {
    if (phase.kind === "running") return;
    let path: string | null = given;
    if (!path) {
      try {
        path = await pickPgnFile();
      } catch (e) {
        phase = { kind: "failed", file: "", error: String(e) };
        dialog.showModal();
        return;
      }
    }
    if (!path) return;
    const file = fileName(path);
    target = { base, name };
    phase = { kind: "running", file, progress: null };
    indexing = null;
    dialog.showModal();
    try {
      const report = await importPgn(
        base,
        path,
        (progress) => {
          if (phase.kind === "running") phase = { ...phase, progress };
        },
        settings.autoIndex,
      );
      indexing = null;
      phase = { kind: "done", file, report };
      onimported?.(report);
    } catch (e) {
      phase = { kind: "failed", file, error: String(e) };
    }
  }

  /** Ferme la boîte si l'import est fini (ouverture directe d'un PGN : pas de bilan à lire). */
  export function dismiss() {
    if (phase.kind === "done") close();
  }

  function close() {
    dialog.close();
    phase = { kind: "idle" };
  }

  // Pendant l'import, Échap ne ferme pas la boîte (l'import ne peut pas être interrompu).
  function onCancel(e: Event) {
    if (phase.kind === "running") e.preventDefault();
    else phase = { kind: "idle" };
  }

  const running = $derived(phase.kind === "running" ? phase : null);
  const stats = $derived.by(() => {
    const p = running?.progress;
    if (!p) return null;
    const share = p.totalBytes > 0 ? p.bytesRead / p.totalBytes : null;
    const rate = p.elapsedMs > 0 ? (p.games / p.elapsedMs) * 1000 : 0;
    const remaining = share && share > 0.02 ? (p.elapsedMs * (1 - share)) / share : null;
    return { share, rate, remaining };
  });

  const indexPct = $derived(indexing ? Math.floor((indexing.done * 100) / Math.max(1, indexing.total)) : null);

  $effect(() => {
    status = running
      ? indexPct !== null
        ? t("dialogs.import.status.indexing", { percent: indexPct })
        : stats?.share != null
          ? t("dialogs.import.status.progress", { file: running.file, percent: Math.floor(stats.share * 100) })
          : t("dialogs.import.status.pending", { file: running.file })
      : "";
  });
</script>

<dialog bind:this={dialog} class="import" aria-labelledby="import-title" oncancel={onCancel}>
  {#if phase.kind === "running"}
    <h2 id="import-title">
      {phase.file && target.name
        ? t("dialogs.import.runningInto", { file: phase.file, name: target.name })
        : t("dialogs.import.running", { file: phase.file })}
    </h2>
    <ProgressBar value={stats?.share ?? null} label={t("dialogs.import.progressLabel")} />
    <dl class="figures tabular">
      <dt>{t("dialogs.import.gamesRead")}</dt>
      <dd>{count(phase.progress?.games ?? 0)}</dd>
      <dt>{t("dialogs.import.progress")}</dt>
      <dd>{stats?.share != null ? t("dialogs.percent", { percent: Math.floor(stats.share * 100) }) : "…"}</dd>
      <dt>{t("dialogs.import.speed")}</dt>
      <dd>{stats ? t("dialogs.import.rate", { rate: count(stats.rate) }) : "…"}</dd>
      <dt>{t("dialogs.import.remaining")}</dt>
      <dd>
        {stats?.remaining != null
          ? t("dialogs.import.remainingAbout", { time: duration(stats.remaining) })
          : t("dialogs.import.estimating")}
      </dd>
    </dl>
    {#if indexPct !== null}
      <p>{t("dialogs.import.indexing", { percent: indexPct })}</p>
    {:else}
      <p class="muted">{t("dialogs.import.listUpdates")}</p>
    {/if}
  {:else if phase.kind === "done"}
    {@const r = phase.report}
    <h2 id="import-title">{r.fatal ? t("dialogs.import.interrupted") : t("dialogs.import.finished")}</h2>
    <p>
      {target.name
        ? t("dialogs.import.doneInto", { count: r.games, file: phase.file, name: target.name, time: duration(r.elapsedMs) })
        : t("dialogs.import.done", { count: r.games, file: phase.file, time: duration(r.elapsedMs) })}
    </p>
    <dl class="figures tabular">
      <dt>{t("dialogs.import.newPlayers")}</dt>
      <dd>{count(r.newPlayers)}</dd>
      <dt>{t("dialogs.import.newEvents")}</dt>
      <dd>{count(r.newEvents)}</dd>
      <dt>{t("dialogs.import.plies")}</dt>
      <dd>{count(r.plies)}</dd>
    </dl>
    {#if r.fatal}
      <p class="problem">{t("dialogs.import.fatal", { error: r.fatal })}</p>
    {/if}
    {#if r.gamesWithErrors > 0}
      <div class="issues">
        <p>
          {#each tParts("dialogs.import.illegal", { count: r.gamesWithErrors }) as part, i (i)}{#if typeof part === "string"}{part}{:else}<span class="warn">!</span>{/if}{/each}
        </p>
        <ul>
          {#each r.errorSamples.slice(0, 5) as issue (issue.gameId)}
            <li>{t("dialogs.import.issue", { n: count(issue.gameId + 1), message: issue.message })}</li>
          {/each}
        </ul>
      </div>
    {/if}
    {#if r.gamesWithVariationErrors > 0}
      <p class="muted">{t("dialogs.import.variation", { count: r.gamesWithVariationErrors })}</p>
    {/if}
    <div class="actions"><Button variant="primary" onclick={close}>{t("common.close")}</Button></div>
  {:else if phase.kind === "failed"}
    <h2 id="import-title">{t("dialogs.import.failed")}</h2>
    <p class="problem">{phase.error}</p>
    <p class="muted">{t("dialogs.import.notModified")}</p>
    <div class="actions"><Button variant="primary" onclick={close}>{t("common.close")}</Button></div>
  {/if}
</dialog>

<style>
  .import {
    width: min(30rem, calc(100vw - 2 * var(--space-4)));
    padding: var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: var(--shadow-lg);
  }
  .import[open] {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .import::backdrop {
    background: var(--overlay);
  }
  h2 {
    font-size: var(--text-lg);
    overflow-wrap: anywhere;
  }
  .figures {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-4);
    margin: 0;
  }
  dt {
    color: var(--text-secondary);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .problem {
    color: var(--danger);
    overflow-wrap: anywhere;
  }
  .issues {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .issues ul {
    margin: 0;
    padding-left: var(--space-5);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
  .warn {
    color: var(--warning);
    font-weight: var(--weight-bold);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
