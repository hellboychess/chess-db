<script lang="ts">
  // Fenêtre « Analyser la partie » (fenêtre Partie) ou « Analyser les parties » (fenêtre
  // Base) : moteur, qualité (un profil Rapide, Équilibrée ou Profonde, ou un temps fixe de
  // 1 à 300 s par coup), cœurs, mémoire du moteur, et la durée estimée avant de lancer.
  // Pour une base, une durée longue est annoncée clairement ; les parties déjà analysées
  // (coups inchangés) sont sautées.
  import { untrack } from "svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { settings } from "$lib/settings.svelte";
  import {
    HASH_SIZES,
    LONG_REVIEW_MS,
    PROFILE_HELP,
    PROFILE_LABELS,
    PROFILES,
    QUALITIES,
    formatDuration,
    isNeural,
    msPerPosition,
    qualityLabel,
  } from "$lib/review";
  import type { EngineConfig, ReviewEstimate, ReviewProfile, ReviewSettings } from "$lib/chess/types";

  type Props = {
    open?: boolean;
    mode: "game" | "base";
    engines: EngineConfig[];
    /** Positions à évaluer (une partie : demi-coups + 1). */
    positions?: number;
    /** Parties à analyser (fenêtre Base) ; `null` pendant le calcul. */
    estimate?: ReviewEstimate | null;
    /** Ce qui est analysé, pour le titre : « 12 parties », « toute la base »… */
    what?: string;
    onstart: (settings: ReviewSettings, workers: number, redo: boolean) => void;
    onmanage?: () => void;
  };
  let { open = $bindable(false), mode, engines, positions = 0, estimate = null, what = "", onstart, onmanage }: Props = $props();

  const uid = $props.id();
  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const cores = typeof navigator !== "undefined" && navigator.hardwareConcurrency ? navigator.hardwareConcurrency : 4;
  const coreChoices = Array.from({ length: cores }, (_, i) => i + 1);

  let engine = $state("");
  /** Qualité choisie : un profil (« fast », « balanced », « deep »), ou un temps fixe (« s:30 »). */
  let choice = $state("balanced");
  let threads = $state(1);
  let hash = $state(256);
  let workers = $state(1);
  let redo = $state(false);

  /** Choix de qualité à partir des réglages gardés et du moteur : un temps fixe reste, un profil cède au moteur. */
  function resetChoice() {
    const fixed = settings.reviewSeconds > 0;
    const enginePick = engines.find((e) => e.id === engine)?.profile ?? "balanced";
    choice = fixed ? `s:${settings.reviewSeconds}` : enginePick;
  }

  // À chaque ouverture : les derniers réglages. Seule l'ouverture compte (`untrack`) :
  // sinon changer de moteur, ou la liste des moteurs relue, remettait le moteur gardé.
  $effect(() => {
    if (!open) return;
    untrack(() => {
      const pick = settings.reviewEngine || settings.engine;
      engine = engines.some((e) => e.id === pick) ? pick : (engines[0]?.id ?? "");
      resetChoice();
      threads = Math.min(cores, settings.reviewThreads);
      hash = settings.reviewHash;
      workers = Math.min(cores, settings.reviewWorkers);
      redo = false;
    });
  });
  // Liste des moteurs relue pendant que la fenêtre est ouverte : le moteur choisi reste,
  // sauf s'il a disparu.
  $effect(() => {
    const list = engines;
    if (untrack(() => open && !list.some((e) => e.id === engine))) {
      engine = list[0]?.id ?? "";
      untrack(resetChoice);
    }
  });

  const picked = $derived(choice.startsWith("s:") ? null : (choice as ReviewProfile));
  const seconds = $derived(picked ? 0 : Number(choice.slice(2)));
  /** Profil envoyé au moteur (ignoré pour un temps fixe). */
  const profile = $derived<ReviewProfile>(picked ?? settings.reviewProfile);

  const toDo = $derived(
    mode === "game" ? positions : estimate ? (redo ? estimate.plies : estimate.plies - estimate.upToDatePlies) : 0,
  );
  const games = $derived(estimate ? (redo ? estimate.games : estimate.games - estimate.upToDate) : 0);
  // Des moteurs en parallèle se gênent un peu (mémoire, cœurs logiques), comme les cœurs d'un seul moteur.
  const config = $derived(engines.find((e) => e.id === engine));
  // Un moteur neuronal tourne sur la carte graphique : les analyses en parallèle ne s'accélèrent pas.
  const duration = $derived(
    mode === "game"
      ? toDo * msPerPosition(config, seconds, threads, profile)
      : (toDo * msPerPosition(config, seconds, 1, profile)) / (isNeural(config) ? 1 : Math.pow(Math.max(1, workers), 0.8)),
  );
  const long = $derived(mode === "base" && duration > LONG_REVIEW_MS);
  const memory = $derived(mode === "base" ? hash * workers : hash);
  const ready = $derived(!!engine && (mode === "game" ? positions > 1 : !!estimate && games > 0));

  function start(e?: Event) {
    e?.preventDefault();
    if (!ready) return;
    settings.reviewEngine = engine;
    settings.reviewSeconds = seconds;
    if (picked) settings.reviewProfile = picked;
    settings.reviewHash = hash;
    if (mode === "game") settings.reviewThreads = threads;
    else settings.reviewWorkers = workers;
    open = false;
    onstart({ engine, seconds, threads: mode === "game" ? threads : 1, hash, profile }, workers, redo);
  }
</script>

<Dialog title={mode === "game" ? "Analyser la partie" : `Analyser ${what}`} bind:open width="31rem" closeLabel="Annuler" closeVariant="secondary">
  <form id="{uid}-form" class="form" onsubmit={start}>
    {#if !engines.length}
      <p>Aucun moteur n'est installé. <button type="button" class="link" onclick={onmanage}>Ajouter un moteur…</button></p>
    {:else}
      <div class="grid">
        <label for="{uid}-engine">Moteur</label>
        <select
          id="{uid}-engine"
          value={engine}
          onchange={(e) => {
            engine = e.currentTarget.value;
            resetChoice();
          }}
        >
          {#each engines as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
        </select>

        <label for="{uid}-quality">Qualité</label>
        <select id="{uid}-quality" bind:value={choice}>
          {#each PROFILES as p (p)}<option value={p}>{PROFILE_LABELS[p]}{p === "balanced" ? " (recommandée)" : ""}</option>{/each}
          <optgroup label="Temps fixe par coup">
            {#each QUALITIES as q (q)}<option value={`s:${q}`}>{qualityLabel(q)}</option>{/each}
          </optgroup>
        </select>

        {#if mode === "game"}
          <label for="{uid}-threads">Cœurs</label>
          <select id="{uid}-threads" bind:value={threads}>
            {#each coreChoices as c (c)}<option value={c}>{c}</option>{/each}
          </select>
        {:else}
          <label for="{uid}-workers">Moteurs en parallèle</label>
          <select id="{uid}-workers" bind:value={workers}>
            {#each coreChoices as c (c)}<option value={c}>{c} (un cœur chacun)</option>{/each}
          </select>
        {/if}

        <label for="{uid}-hash">Mémoire (Hash)</label>
        <select id="{uid}-hash" bind:value={hash}>
          {#each HASH_SIZES as h (h)}<option value={h}>{h < 1024 ? `${h} Mo` : `${h / 1024} Go`}</option>{/each}
        </select>
      </div>

      {#if picked}
        <p class="advice" class:warning={picked === "deep"}>
          {PROFILE_HELP[picked]}
          {#if picked === "deep" && ready}Durée estimée : <strong>{formatDuration(duration)}</strong>.{/if}
        </p>
      {:else}
        <p class="hint">Le moteur réfléchit {qualityLabel(seconds).replace(" par coup", "")} sur chaque position de la partie.</p>
      {/if}
      {#if mode === "base" && workers > 1}
        <p class="hint">Mémoire totale : {memory < 1024 ? `${memory} Mo` : `${(memory / 1024).toLocaleString("fr-FR")} Go`}.</p>
      {/if}

      {#if mode === "base"}
        {#if !estimate}
          <p class="muted" aria-live="polite">Calcul du nombre de parties…</p>
        {:else}
          <p>
            {fmt(estimate.games)} partie{estimate.games > 1 ? "s" : ""}{#if estimate.upToDate && !redo}, dont {fmt(estimate.upToDate)} déjà
              analysée{estimate.upToDate > 1 ? "s" : ""} (sautée{estimate.upToDate > 1 ? "s" : ""}){/if}.
          </p>
          {#if estimate.upToDate}
            <label class="check"><input type="checkbox" bind:checked={redo} /> Refaire aussi les parties déjà analysées</label>
          {/if}
          <p class="hint">
            Chaque partie analysée est remplacée dans la base par sa version annotée : signes ?!, ? et ??, commentaire « Erreur. Cc3
            était meilleur. » et ligne du moteur en variante. Les annotations déjà présentes sont gardées.
          </p>
        {/if}
      {/if}

      {#if ready}
        <p class="duration" class:long>
          Durée estimée : <strong>{formatDuration(duration)}</strong>{#if mode === "game"}{" pour "}{fmt(toDo)} positions{:else}{" pour "}{fmt(games)} partie{games > 1
              ? "s"
              : ""}{/if}.
        </p>
        {#if long}
          <p class="warning" role="alert">
            C'est long : l'ordinateur calculera pendant tout ce temps. Vous pourrez arrêter l'analyse à tout moment ; les parties
            déjà faites restent enregistrées, et une nouvelle analyse reprendra là où elle s'est arrêtée.
          </p>
        {/if}
      {:else if mode === "game" && positions <= 1}
        <p class="muted">Aucun coup à analyser.</p>
      {:else if mode === "base" && estimate && games === 0}
        <p class="muted">Toutes ces parties sont déjà analysées.</p>
      {/if}
    {/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="{uid}-form" disabled={!ready}>{long ? "Lancer quand même" : "Lancer l'analyse"}</Button>
  {/snippet}
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .form p {
    margin: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-2) var(--space-3);
    align-items: center;
  }
  select {
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input, var(--bg-surface));
    color: var(--text-primary);
    font: inherit;
  }
  .hint,
  .muted {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .advice {
    font-size: var(--text-sm);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .duration strong {
    font-variant-numeric: tabular-nums;
  }
  .duration.long strong {
    color: var(--warning);
  }
  .warning {
    padding: var(--space-2);
    border: 1px solid var(--warning);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    font-size: var(--text-sm);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
