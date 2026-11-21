<script lang="ts">
  // Import d'un fichier PGN : choix du fichier, progression, puis bilan.
  // La boîte est modale pendant l'import : le backend refuse les autres
  // commandes tant qu'il écrit dans la base.
  import { importPgn, onIndexProgress, pickPgnFile } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import type { ImportProgress, ImportReport, IndexProgress } from "$lib/chess/types";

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
  const fmt = (n: number) => Math.round(n).toLocaleString("fr-FR");
  function duration(ms: number) {
    const s = Math.round(ms / 1000);
    return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, "0")} s`;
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
  export async function start(base: string, name = "") {
    if (phase.kind === "running") return;
    let path: string | null;
    try {
      path = await pickPgnFile();
    } catch (e) {
      phase = { kind: "failed", file: "", error: String(e) };
      dialog.showModal();
      return;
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
        ? `Index des positions : ${indexPct} %`
        : `Import de ${running.file}${stats?.share != null ? ` : ${Math.floor(stats.share * 100)} %` : "…"}`
      : "";
  });
</script>

<dialog bind:this={dialog} class="import" aria-labelledby="import-title" oncancel={onCancel}>
  {#if phase.kind === "running"}
    <h2 id="import-title">Import de {phase.file}{target.name ? ` dans ${target.name}` : ""}</h2>
    <ProgressBar value={stats?.share ?? null} label="Avancement de l'import" />
    <dl class="figures tabular">
      <dt>Parties lues</dt>
      <dd>{fmt(phase.progress?.games ?? 0)}</dd>
      <dt>Avancement</dt>
      <dd>{stats?.share != null ? `${Math.floor(stats.share * 100)} %` : "…"}</dd>
      <dt>Vitesse</dt>
      <dd>{stats ? `${fmt(stats.rate)} parties/s` : "…"}</dd>
      <dt>Temps restant</dt>
      <dd>{stats?.remaining != null ? `environ ${duration(stats.remaining)}` : "estimation…"}</dd>
    </dl>
    {#if indexPct !== null}
      <p>Parties enregistrées. Construction de l'index des positions : {indexPct} %</p>
    {:else}
      <p class="muted">La liste se met à jour à la fin de l'import.</p>
    {/if}
  {:else if phase.kind === "done"}
    {@const r = phase.report}
    <h2 id="import-title">{r.fatal ? "Import interrompu" : "Import terminé"}</h2>
    <p>
      {fmt(r.games)} partie{r.games > 1 ? "s" : ""} importée{r.games > 1 ? "s" : ""} depuis {phase.file}{target.name ? ` dans ${target.name}` : ""}
        en {duration(r.elapsedMs)}.
    </p>
    <dl class="figures tabular">
      <dt>Nouveaux joueurs</dt>
      <dd>{fmt(r.newPlayers)}</dd>
      <dt>Nouveaux tournois</dt>
      <dd>{fmt(r.newEvents)}</dd>
      <dt>Demi-coups</dt>
      <dd>{fmt(r.plies)}</dd>
    </dl>
    {#if r.fatal}
      <p class="problem">
        La lecture s'est arrêtée sur une erreur : {r.fatal}. Les parties lues avant l'erreur sont dans la base.
      </p>
    {/if}
    {#if r.gamesWithErrors > 0}
      <div class="issues">
        <p>
          {fmt(r.gamesWithErrors)} partie{r.gamesWithErrors > 1 ? "s" : ""} contien{r.gamesWithErrors > 1 ? "nent" : "t"} un
          coup illégal ou une position invalide. Elles sont importées jusqu'au dernier coup valide et marquées
          d'un <span class="warn">!</span> dans la liste.
        </p>
        <ul>
          {#each r.errorSamples.slice(0, 5) as issue (issue.gameId)}
            <li><span class="tabular">Partie {fmt(issue.gameId + 1)}</span> : {issue.message}</li>
          {/each}
        </ul>
      </div>
    {/if}
    {#if r.gamesWithVariationErrors > 0}
      <p class="muted">
        {fmt(r.gamesWithVariationErrors)} partie{r.gamesWithVariationErrors > 1 ? "s ont" : " a"} une variante
        contenant un coup illégal : la variante est conservée jusqu'à ce coup.
      </p>
    {/if}
    <div class="actions"><Button variant="primary" onclick={close}>Fermer</Button></div>
  {:else if phase.kind === "failed"}
    <h2 id="import-title">Import impossible</h2>
    <p class="problem">{phase.error}</p>
    <p class="muted">La base n'a pas été modifiée.</p>
    <div class="actions"><Button variant="primary" onclick={close}>Fermer</Button></div>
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
