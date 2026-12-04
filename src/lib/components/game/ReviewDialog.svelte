<script lang="ts">
  // Fenêtre « Analyser la partie » (fenêtre Partie) ou « Analyser les parties » (fenêtre
  // Base) : moteur, qualité (un profil Rapide, Équilibrée ou Profonde, ou un temps fixe de
  // 1 à 300 s par coup), cœurs, mémoire du moteur, et la durée estimée avant de lancer.
  // Pour une base, une durée longue est annoncée clairement ; les parties déjà analysées
  // (coups inchangés) sont sautées. Les commentaires de l'IA (case « Ajouter les commentaires de l'IA ») :
  // une partie, ou la sélection d'une base avec le coût de tout le lot, confirmé avant de lancer.
  import { untrack } from "svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { settings } from "$lib/settings.svelte";
  import { aiStatus } from "$lib/api";
  import { fmt, t, tParts } from "$lib/i18n/index.svelte";
  import {
    HASH_SIZES,
    LONG_REVIEW_MS,
    PROFILE_HELP,
    PROFILE_LABELS,
    PROFILES,
    QUALITIES,
    fixedTime,
    formatDuration,
    hashSize,
    isNeural,
    msPerPosition,
    qualityLabel,
  } from "$lib/review";
  import type { AiEstimate, AiLevel, AiStatus, BaseAiEstimate, EngineConfig, ReviewEstimate, ReviewProfile, ReviewSettings } from "$lib/chess/types";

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
    /** Estimation du coût du commentaire par l'IA (la partie, ou la sélection d'une base : `redo` compte aussi les parties déjà commentées) ; absente : pas de commentaires de l'IA. */
    aiEstimate?: (level: AiLevel, redo: boolean) => Promise<AiEstimate | BaseAiEstimate>;
    /** `ai` : niveau de réflexion si « Ajouter les commentaires de l'IA » est coché, sinon `null` ; `aiRedo` : (base) commenter aussi les parties déjà commentées. */
    onstart: (settings: ReviewSettings, workers: number, redo: boolean, ai: AiLevel | null, aiRedo: boolean) => void;
    onmanage?: () => void;
  };
  let { open = $bindable(false), mode, engines, positions = 0, estimate = null, what = "", aiEstimate, onstart, onmanage }: Props = $props();

  const uid = $props.id();
  const cores = typeof navigator !== "undefined" && navigator.hardwareConcurrency ? navigator.hardwareConcurrency : 4;
  const coreChoices = Array.from({ length: cores }, (_, i) => i + 1);

  let engine = $state("");
  /** Qualité choisie : un profil (« fast », « balanced », « deep »), ou un temps fixe (« s:30 »). */
  let choice = $state("balanced");
  let threads = $state(1);
  let hash = $state(256);
  let workers = $state(1);
  let redo = $state(false);
  let aiOn = $state(false);
  let aiLevel = $state<AiLevel>("medium");
  let ai = $state<AiStatus | null>(null);
  let aiRedo = $state(false);
  let confirmOpen = $state(false);
  let aiCost = $state<AiEstimate | BaseAiEstimate | null>(null);
  let aiFailed = $state(false);
  const AI_LEVELS: [AiLevel, "review.ai.low" | "review.ai.medium" | "review.ai.high"][] = [
    ["low", "review.ai.low"],
    ["medium", "review.ai.medium"],
    ["high", "review.ai.high"],
  ];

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
      aiOn = false;
      aiRedo = false;
      confirmOpen = false;
      aiLevel = settings.aiLevel;
      aiCost = null;
      ai = null;
      if (aiEstimate) void aiStatus().then((s) => (ai = s)).catch(() => (ai = { provider: null, supportsReasoning: false }));
    });
  });
  // Estimation du coût : à l'ouverture (case cochée) et à chaque changement de niveau ; la plus récente seule compte.
  let aiSeq = 0;
  $effect(() => {
    const level = aiLevel;
    const again = aiRedo;
    const wanted = open && aiOn && !!ai?.provider && !!aiEstimate;
    if (!wanted) return;
    const seq = ++aiSeq;
    untrack(() => {
      aiCost = null;
      aiFailed = false;
      void aiEstimate!(level, again)
        .then((e) => seq === aiSeq && (aiCost = e))
        .catch(() => seq === aiSeq && (aiFailed = true));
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
  // Lot : jamais plus de moteurs que de parties ; les cœurs choisis sont partagés entre eux.
  const engineCount = $derived(Math.max(1, Math.min(workers, games || 1)));
  const perEngine = $derived(mode === "game" ? threads : Math.max(1, Math.floor(threads / engineCount)));
  // Des moteurs en parallèle se gênent un peu (mémoire, cœurs logiques), comme les cœurs d'un seul moteur.
  const config = $derived(engines.find((e) => e.id === engine));
  // Un moteur neuronal tourne sur la carte graphique : les analyses en parallèle ne s'accélèrent pas.
  const duration = $derived(
    mode === "game"
      ? toDo * msPerPosition(config, seconds, threads, profile)
      : (toDo * msPerPosition(config, seconds, perEngine, profile)) / (isNeural(config) ? 1 : Math.pow(engineCount, 0.8)),
  );
  const long = $derived(mode === "base" && duration > LONG_REVIEW_MS);
  const memory = $derived(mode === "base" ? hash * engineCount : hash);
  /** Lot de commentaires de l'IA demandé pour une base. */
  const baseAi = $derived(mode === "base" && aiOn && !!ai?.provider && !!aiEstimate);
  /** Parties à commenter ; `null` tant que l'estimation n'est pas là. */
  const aiRequests = $derived(aiCost && "requests" in aiCost ? aiCost.requests : null);
  /** Sans rien à analyser par le moteur, le lot peut ne faire que les commentaires. */
  const ready = $derived(
    !!engine && (mode === "game" ? positions > 1 : !!estimate && (games > 0 ? !baseAi || !!aiCost : baseAi && !!aiRequests)),
  );

  function start(e?: Event) {
    e?.preventDefault();
    if (!ready) return;
    if (baseAi && !!aiRequests && !confirmOpen) {
      confirmOpen = true;
      return;
    }
    confirmOpen = false;
    settings.reviewEngine = engine;
    settings.reviewSeconds = seconds;
    if (picked) settings.reviewProfile = picked;
    settings.reviewHash = hash;
    settings.reviewThreads = threads;
    if (mode === "base") settings.reviewWorkers = workers;
    const aiAsked = mode === "game" && aiOn && !!ai?.provider;
    if (aiAsked) settings.aiLevel = aiLevel;
    open = false;
    const aiBase = baseAi && !!aiRequests;
    if (aiBase) settings.aiLevel = aiLevel;
    onstart({ engine, seconds, threads, hash, profile }, workers, redo, aiAsked || aiBase ? aiLevel : null, aiRedo);
  }
</script>

<Dialog title={mode === "game" ? t("review.dialog.titleGame") : t("review.dialog.titleBase", { what })} bind:open width="31rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <form id="{uid}-form" class="form" onsubmit={start}>
    {#if !engines.length}
      <p>
        {#each tParts("review.engine.none") as part}
          {#if typeof part === "string"}{part}{:else}<button type="button" class="link" onclick={onmanage}>{t("review.engine.add")}</button>{/if}
        {/each}
      </p>
    {:else}
      <div class="grid">
        <label for="{uid}-engine">{t("review.field.engine")}</label>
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

        <label for="{uid}-quality">{t("review.field.quality")}</label>
        <select id="{uid}-quality" bind:value={choice}>
          {#each PROFILES as p (p)}<option value={p}>{t(p === "balanced" ? "review.profile.balancedRecommended" : PROFILE_LABELS[p])}</option>{/each}
          <optgroup label={t("review.quality.fixed")}>
            {#each QUALITIES as q (q)}<option value={`s:${q}`}>{qualityLabel(q)}</option>{/each}
          </optgroup>
        </select>

        <label for="{uid}-threads">{t("review.field.cores")}</label>
        <select id="{uid}-threads" bind:value={threads}>
          {#each coreChoices as c (c)}<option value={c}>{c}</option>{/each}
        </select>
        {#if mode === "base"}
          <label for="{uid}-workers">{t("review.field.workers")}</label>
          <select id="{uid}-workers" bind:value={workers}>
            {#each coreChoices as c (c)}<option value={c}>{c}</option>{/each}
          </select>
        {/if}

        <label for="{uid}-hash">{t("review.field.hash")}</label>
        <select id="{uid}-hash" bind:value={hash}>
          {#each HASH_SIZES as h (h)}<option value={h}>{hashSize(h)}</option>{/each}
        </select>
      </div>

      {#if picked}
        <p class="advice" class:warning={picked === "deep"}>
          {t(PROFILE_HELP[picked])}
          {#if picked === "deep" && ready}
            {#each tParts("review.duration.estimate") as part}
              {#if typeof part === "string"}{part}{:else}<strong>{formatDuration(duration)}</strong>{/if}
            {/each}
          {/if}
        </p>
      {:else}
        <p class="hint">{t("review.hint.thinks", { time: fixedTime(seconds) })}</p>
      {/if}
      {#if mode === "base" && estimate}
        <p class="hint">{t("review.hint.perEngine", { count: engineCount, cores: perEngine })}</p>
      {/if}
      {#if mode === "base" && engineCount > 1}
        <p class="hint">{t("review.hash.total", { size: hashSize(memory) })}</p>
      {/if}

      {#if mode === "base"}
        {#if !estimate}
          <p class="muted" aria-live="polite">{t("review.base.counting")}</p>
        {:else}
          <p>
            {#if estimate.upToDate && !redo}
              {t("review.base.estimateSkipped", { games: t("common.games", { count: estimate.games }), skipped: t("review.base.skipped", { count: estimate.upToDate }) })}
            {:else}
              {t("review.base.estimate", { games: t("common.games", { count: estimate.games }) })}
            {/if}
          </p>
          {#if estimate.upToDate}
            <label class="check"><input type="checkbox" bind:checked={redo} /> {t("review.base.redo")}</label>
          {/if}
          <p class="hint">{t("review.base.annotateHint")}</p>
        {/if}
      {/if}

      {#if aiEstimate}
        <div class="ai">
          <label class="check"><input type="checkbox" bind:checked={aiOn} disabled={!ai?.provider} /> {t("review.ai.comment")}</label>
          {#if ai && !ai.provider}
            <p class="hint">{t("review.ai.noProvider")}</p>
          {:else if aiOn && ai}
            <div class="grid">
              <label for="{uid}-ailevel">{t("review.ai.level")}</label>
              <select id="{uid}-ailevel" bind:value={aiLevel} disabled={!ai.supportsReasoning}>
                {#each AI_LEVELS as [value, label] (value)}<option {value}>{t(label)}</option>{/each}
              </select>
            </div>
            {#if !ai.supportsReasoning}
              <p class="hint">{t("review.ai.noReasoning")}</p>
            {/if}
            {#if mode === "base"}
              <label class="check"><input type="checkbox" bind:checked={aiRedo} /> {t("review.ai.redo")}</label>
            {/if}
            <p class="hint" aria-live="polite">
              {#if aiFailed}
                {t("review.ai.estimateFailed")}
              {:else if !aiCost}
                {t("review.ai.estimating")}
              {:else if aiRequests === 0}
                {t("review.ai.baseNone")}
              {:else}
                {#if aiRequests !== null}
                  {t("review.ai.baseTokens", { games: t("common.games", { count: aiRequests }), input: fmt(aiCost.inputTokens), output: fmt(aiCost.outputTokensExpected), max: fmt(aiCost.outputTokensMax) })}
                {:else}
                  {t("review.ai.tokens", { input: fmt(aiCost.inputTokens), output: fmt(aiCost.outputTokensExpected), max: fmt(aiCost.outputTokensMax) })}
                {/if}
                {#if aiCost.subscription}
                  {aiRequests !== null ? t("review.ai.baseSubscription", { requests: t("review.ai.requests", { count: aiRequests }) }) : t("review.ai.subscription")}
                {:else if aiCost.cost !== null && aiCost.costMax !== null}
                  {t("review.ai.cost", { cost: fmt(aiCost.cost, { style: "currency", currency: "USD" }), max: fmt(aiCost.costMax, { style: "currency", currency: "USD" }), date: aiCost.priceDate ?? "" })}
                {:else}
                  {t("review.ai.noPrice")}
                {/if}
              {/if}
            </p>
          {/if}
        </div>
      {/if}

      {#if ready}
        <p class="duration" class:long>
          {#each mode === "game" ? tParts("review.duration.positions", { positions: toDo }) : tParts("review.duration.games", { count: games }) as part}
            {#if typeof part === "string"}{part}{:else}<strong>{formatDuration(duration)}</strong>{/if}
          {/each}
        </p>
        {#if long}
          <p class="warning" role="alert">{t("review.duration.long")}</p>
        {/if}
      {:else if mode === "game" && positions <= 1}
        <p class="muted">{t("review.dialog.noMove")}</p>
      {:else if mode === "base" && estimate && games === 0}
        <p class="muted">{t("review.base.allDone")}</p>
      {/if}
    {/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="{uid}-form" disabled={!ready}>{long ? t("review.dialog.startAnyway") : t("review.dialog.start")}</Button>
  {/snippet}
</Dialog>

<Dialog title={t("review.ai.confirmTitle")} bind:open={confirmOpen} width="30rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <p>{t("review.ai.confirmText", { games: t("common.games", { count: aiRequests ?? 0 }) })}</p>
  {#if aiCost}
    <p class="hint">
      {t("review.ai.baseTokens", { games: t("common.games", { count: aiRequests ?? 0 }), input: fmt(aiCost.inputTokens), output: fmt(aiCost.outputTokensExpected), max: fmt(aiCost.outputTokensMax) })}
      {#if aiCost.subscription}
        {t("review.ai.baseSubscription", { requests: t("review.ai.requests", { count: aiRequests ?? 0 }) })}
      {:else if aiCost.cost !== null && aiCost.costMax !== null}
        {t("review.ai.cost", { cost: fmt(aiCost.cost, { style: "currency", currency: "USD" }), max: fmt(aiCost.costMax, { style: "currency", currency: "USD" }), date: aiCost.priceDate ?? "" })}
      {:else}
        {t("review.ai.noPrice")}
      {/if}
    </p>
  {/if}
  {#snippet actions()}
    <Button variant="primary" onclick={() => start()}>{t("review.ai.confirmGo")}</Button>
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
  .ai {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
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
