<script lang="ts">
  // Fenêtre Rechercher (recherche multi-critères) de la fenêtre Base : joueurs
  // (couleurs ignorées au besoin), tournoi, lieu, résultat, dates, Elo, codes ECO,
  // longueur, position, cadence et parties annotées. Tous les critères se combinent ; la
  // liste de la base ne garde que les parties qui les remplissent tous (ou, avec
  // « Masquer les parties trouvées », celles qui ne les remplissent pas).
  // Les recherches lancées d'ici sont gardées (recherches récentes).
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import SetupDialog from "$lib/components/shell/SetupDialog.svelte";
  import NameField from "./NameField.svelte";
  import type { Cadence, EloMode, GameQuery, ResultFilter } from "$lib/chess/types";
  import {
    CADENCE_LABELS,
    CADENCES,
    criteriaOf,
    describe,
    ecoNumber,
    ELO_MODE_LABELS,
    forgetSearches,
    formatDate,
    formatEcoRange,
    movesFromPliesMax,
    movesFromPliesMin,
    parseDate,
    parseEcoRange,
    pliesFromMovesMax,
    pliesFromMovesMin,
    recentSearches,
    RESULT_LABELS,
    type RecentSearch,
    type SearchCriteria,
  } from "$lib/search";

  type Position = { fen: string; label: string };
  type Props = {
    open?: boolean;
    base: string;
    /** Requête de la liste : la fenêtre s'ouvre sur ses critères. */
    query: GameQuery;
    positionLabel?: string;
    /** Position de l'aperçu, proposée comme position à chercher. */
    previewPosition?: Position | null;
    onsearch: (criteria: SearchCriteria, positionLabel: string) => void;
  };
  let { open = $bindable(false), base, query, positionLabel = "", previewPosition = null, onsearch }: Props = $props();

  const uid = $props.id();

  // --- Formulaire (texte tel que saisi) ---
  let white = $state("");
  let black = $state("");
  let ignoreColors = $state(false);
  let event = $state("");
  let site = $state("");
  let result = $state<ResultFilter | "">("");
  let dateFrom = $state("");
  let dateTo = $state("");
  let eloMin = $state("");
  let eloMax = $state("");
  let eloMode = $state<EloMode>("both");
  let eco = $state("");
  let movesMin = $state("");
  let movesMax = $state("");
  let cadenceOn = $state<Record<Cadence, boolean>>({ blitz: true, rapid: true, classical: true });
  let annotated = $state(false);
  let invert = $state(false);
  let position = $state<Position | null>(null);

  let recent = $state<RecentSearch[]>([]);
  let setupOpen = $state(false);
  let ecoOpen = $state(false);
  let submitted = $state(false);

  function fill(c: SearchCriteria, label: string) {
    white = c.white ?? "";
    black = c.black ?? "";
    ignoreColors = !!c.ignoreColors;
    event = c.event ?? "";
    site = c.site ?? "";
    result = c.result ?? "";
    dateFrom = formatDate(c.dateMin);
    dateTo = formatDate(c.dateMax);
    eloMin = c.eloMin == null ? "" : String(c.eloMin);
    eloMax = c.eloMax == null ? "" : String(c.eloMax);
    eloMode = c.eloMode ?? "both";
    eco = formatEcoRange(c.ecoMin, c.ecoMax);
    movesMin = c.pliesMin == null ? "" : String(movesFromPliesMin(c.pliesMin));
    movesMax = c.pliesMax == null ? "" : String(movesFromPliesMax(c.pliesMax));
    annotated = !!c.annotated;
    // Pas de cadences données : les trois cochées (pas de filtre).
    const cad = c.cadences?.length ? c.cadences : CADENCES;
    for (const k of CADENCES) cadenceOn[k] = cad.includes(k);
    invert = !!c.invert;
    position = c.position ? { fen: c.position, label: label || "position saisie" } : null;
  }

  let wasOpen = false;
  $effect(() => {
    if (open && !wasOpen) {
      fill(criteriaOf(query), positionLabel);
      recent = recentSearches();
      submitted = false;
      ecoOpen = false;
    }
    wasOpen = open;
  });

  function clear() {
    fill({}, "");
    submitted = false;
  }

  // --- Lecture des champs ---
  const elo = (t: string): number | null | undefined => {
    if (!t.trim()) return null;
    const n = Number(t.trim());
    return Number.isInteger(n) && n >= 0 && n <= 4000 ? n : undefined;
  };
  const count = (t: string): number | null | undefined => {
    if (!t.trim()) return null;
    const n = Number(t.trim());
    return Number.isInteger(n) && n >= 0 && n <= 1000 ? n : undefined;
  };
  const parsed = $derived({
    dateMin: parseDate(dateFrom, false),
    dateMax: parseDate(dateTo, true),
    eloMin: elo(eloMin),
    eloMax: elo(eloMax),
    eco: parseEcoRange(eco),
    movesMin: count(movesMin),
    movesMax: count(movesMax),
  });
  const errors = $derived({
    date:
      parsed.dateMin === undefined || parsed.dateMax === undefined
        ? "Date incomprise : écrivez par exemple 2015, 2015.06 ou 21/06/2015."
        : parsed.dateMin != null && parsed.dateMax != null && parsed.dateMin > parsed.dateMax
          ? "La première date est après la seconde."
          : "",
    elo:
      parsed.eloMin === undefined || parsed.eloMax === undefined
        ? "Elo : un nombre entre 0 et 4000."
        : parsed.eloMin != null && parsed.eloMax != null && parsed.eloMin > parsed.eloMax
          ? "L'Elo minimum dépasse le maximum."
          : "",
    eco: parsed.eco === undefined ? "Code ECO incompris : écrivez par exemple B90, B9 (B90 à B99), B ou A00-E99." : "",
    moves:
      parsed.movesMin === undefined || parsed.movesMax === undefined
        ? "Longueur : un nombre de coups."
        : parsed.movesMin != null && parsed.movesMax != null && parsed.movesMin > parsed.movesMax
          ? "Le nombre de coups minimum dépasse le maximum."
          : "",
  });
  const invalid = $derived(Object.values(errors).some(Boolean));

  // Au moins une cadence reste cochée : décocher la dernière est refusé (case désactivée).
  const cadenceCount = $derived(CADENCES.filter((k) => cadenceOn[k]).length);
  /** Cadences retenues ; vide quand les trois le sont (pas de filtre). */
  function cadenceList(): Cadence[] {
    const on = CADENCES.filter((k) => cadenceOn[k]);
    return on.length === CADENCES.length ? [] : on;
  }

  function criteria(): SearchCriteria {
    return {
      white: white.trim(),
      black: black.trim(),
      ignoreColors,
      event: event.trim(),
      site: site.trim(),
      result: result || null,
      dateMin: parsed.dateMin ?? null,
      dateMax: parsed.dateMax ?? null,
      eloMin: parsed.eloMin ?? null,
      eloMax: parsed.eloMax ?? null,
      eloMode,
      ecoMin: parsed.eco?.min ?? null,
      ecoMax: parsed.eco?.max ?? null,
      pliesMin: parsed.movesMin == null ? null : pliesFromMovesMin(parsed.movesMin),
      pliesMax: parsed.movesMax == null ? null : pliesFromMovesMax(parsed.movesMax),
      annotated,
      position: position?.fen ?? null,
      cadences: cadenceList(),
      invert,
    };
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    submitted = true;
    if (invalid) return;
    onsearch(criteria(), position?.label ?? "");
    open = false;
  }

  function useRecent(i: number) {
    const r = recent[i];
    if (r) fill(r.criteria, r.positionLabel);
  }

  // --- Sélecteur ECO : lettre puis dizaine ---
  const LETTERS = ["A", "B", "C", "D", "E"];
  function pickEco(letter: string, tens: number | null) {
    eco = tens === null ? `${letter}00–${letter}99` : `${letter}${tens}0–${letter}${tens}9`;
    ecoOpen = false;
  }
  const ecoSelected = (letter: string, tens: number) => {
    const r = parsed.eco;
    return !!r && r.min <= ecoNumber(letter, tens * 10) && r.max >= ecoNumber(letter, tens * 10 + 9);
  };
</script>

<Dialog title="Rechercher des parties" bind:open width="40rem" closeLabel="Annuler" closeVariant="secondary">
  <form id="{uid}-form" class="form" onsubmit={submit} novalidate>
    {#if recent.length}
      <div class="row">
        <label for="{uid}-recent">Récentes</label>
        <div class="line">
          <select id="{uid}-recent" class="grow" value="" onchange={(e) => (useRecent(Number(e.currentTarget.value)), (e.currentTarget.value = ""))}>
            <option value="" disabled>Reprendre une recherche récente…</option>
            {#each recent as r, i (i)}
              <option value={i}>{describe(r.criteria, r.positionLabel).join(" · ")}</option>
            {/each}
          </select>
          <button type="button" class="link" onclick={() => (forgetSearches(), (recent = []))}>Oublier</button>
        </div>
      </div>
    {/if}

    <div class="row">
      <label for="{uid}-white">{ignoreColors ? "Joueur" : "Blancs"}</label>
      <NameField {base} kind="player" id="{uid}-white" bind:value={white} placeholder="Nom ou morceau de nom" />
    </div>
    <div class="row">
      <label for="{uid}-black">{ignoreColors ? "Adversaire" : "Noirs"}</label>
      <NameField {base} kind="player" id="{uid}-black" bind:value={black} placeholder="Nom ou morceau de nom" />
    </div>
    <div class="row">
      <span></span>
      <label class="check"><input type="checkbox" bind:checked={ignoreColors} /> Ignorer les couleurs (chaque joueur avec les Blancs ou les Noirs)</label>
    </div>
    <div class="row">
      <label for="{uid}-event">Tournoi</label>
      <NameField {base} kind="event" id="{uid}-event" bind:value={event} />
    </div>
    <div class="row">
      <label for="{uid}-site">Lieu</label>
      <NameField {base} kind="site" id="{uid}-site" bind:value={site} />
    </div>

    <div class="row">
      <label for="{uid}-result">Résultat</label>
      <select id="{uid}-result" bind:value={result}>
        <option value="">Tous</option>
        {#each Object.entries(RESULT_LABELS) as [v, label] (v)}
          <option value={v}>{label}</option>
        {/each}
      </select>
    </div>

    <div class="row">
      <label for="{uid}-date">Dates</label>
      <div class="line">
        <input id="{uid}-date" class="short" type="text" bind:value={dateFrom} placeholder="depuis" aria-label="Depuis la date" aria-invalid={submitted && !!errors.date} />
        <span class="muted">à</span>
        <input class="short" type="text" bind:value={dateTo} placeholder="jusqu'à" aria-label="Jusqu'à la date" aria-invalid={submitted && !!errors.date} />
        <span class="hint muted">2015, 2015.06 ou 21/06/2015</span>
      </div>
    </div>
    {#if submitted && errors.date}<p class="error">{errors.date}</p>{/if}

    <div class="row">
      <label for="{uid}-elo">Elo</label>
      <div class="line">
        <input id="{uid}-elo" class="num" type="text" inputmode="numeric" bind:value={eloMin} placeholder="min." aria-label="Elo minimum" aria-invalid={submitted && !!errors.elo} />
        <span class="muted">à</span>
        <input class="num" type="text" inputmode="numeric" bind:value={eloMax} placeholder="max." aria-label="Elo maximum" aria-invalid={submitted && !!errors.elo} />
        <select bind:value={eloMode} aria-label="Elo de qui">
          {#each Object.entries(ELO_MODE_LABELS) as [v, label] (v)}
            <option value={v}>{label}</option>
          {/each}
        </select>
      </div>
    </div>
    {#if submitted && errors.elo}<p class="error">{errors.elo}</p>{/if}

    <div class="row">
      <label for="{uid}-eco">ECO</label>
      <div class="line eco">
        <input id="{uid}-eco" class="short" type="text" bind:value={eco} placeholder="B90–B99" aria-invalid={submitted && !!errors.eco} spellcheck="false" />
        <button type="button" class="picker" aria-expanded={ecoOpen} aria-controls="{uid}-eco-grid" onclick={() => (ecoOpen = !ecoOpen)} title="Choisir une famille de codes">Choisir ▾</button>
        <span class="hint muted">code du tag, sinon déduit des coups</span>
        {#if ecoOpen}
          <div class="eco-grid" id="{uid}-eco-grid" role="group" aria-label="Codes ECO">
            {#each LETTERS as letter (letter)}
              <button type="button" class="letter" onclick={() => pickEco(letter, null)} title="{letter}00 à {letter}99">{letter}</button>
              {#each Array.from({ length: 10 }, (_, t) => t) as t (t)}
                <button type="button" class:on={ecoSelected(letter, t)} onclick={() => pickEco(letter, t)} title="{letter}{t}0 à {letter}{t}9">{letter}{t}</button>
              {/each}
            {/each}
          </div>
        {/if}
      </div>
    </div>
    {#if submitted && errors.eco}<p class="error">{errors.eco}</p>{/if}

    <div class="row">
      <label for="{uid}-moves">Longueur</label>
      <div class="line">
        <input id="{uid}-moves" class="num" type="text" inputmode="numeric" bind:value={movesMin} placeholder="min." aria-label="Coups minimum" aria-invalid={submitted && !!errors.moves} />
        <span class="muted">à</span>
        <input class="num" type="text" inputmode="numeric" bind:value={movesMax} placeholder="max." aria-label="Coups maximum" aria-invalid={submitted && !!errors.moves} />
        <span class="muted">coups</span>
      </div>
    </div>
    {#if submitted && errors.moves}<p class="error">{errors.moves}</p>{/if}

    <div class="row">
      <span class="label">Cadence</span>
      <div class="line">
        {#each CADENCES as k (k)}
          <label class="check" title={cadenceOn[k] && cadenceCount === 1 ? "Au moins une cadence reste cochée" : undefined}>
            <input type="checkbox" bind:checked={cadenceOn[k]} disabled={cadenceOn[k] && cadenceCount === 1} /> {CADENCE_LABELS[k]}
          </label>
        {/each}
      </div>
    </div>

    <div class="row">
      <span class="label">Position</span>
      <div class="line">
        <span class="position grow" title={position ? "Parties qui atteignent cette position (60 premiers demi-coups), transpositions comprises" : ""}>
          {#if position}<strong>{position.label}</strong>{:else}<span class="muted">aucune</span>{/if}
        </span>
        {#if previewPosition}
          <Button compact variant="ghost" onclick={() => (position = { ...previewPosition! })} title="La position affichée dans l'aperçu : {previewPosition.label}">Aperçu</Button>
        {/if}
        <Button compact variant="ghost" onclick={() => (setupOpen = true)}>Saisir…</Button>
        {#if position}
          <Button compact variant="ghost" onclick={() => (position = null)}>Retirer</Button>
        {/if}
      </div>
    </div>

    <div class="row">
      <span></span>
      <label class="check"><input type="checkbox" bind:checked={annotated} /> Parties annotées seulement (variantes, commentaires ou symboles)</label>
    </div>

    <div class="row">
      <span></span>
      <label class="check" title="Montre toutes les parties sauf celles qui répondent aux critères"><input type="checkbox" bind:checked={invert} /> Masquer les parties trouvées</label>
    </div>

    <div class="row foot">
      <span></span>
      <button type="button" class="link" onclick={clear}>Effacer tous les critères</button>
    </div>
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="{uid}-form">Rechercher</Button>
  {/snippet}
</Dialog>

<SetupDialog
  bind:open={setupOpen}
  initial={position?.fen ?? previewPosition?.fen}
  title="Position à rechercher"
  applyLabel="Choisir"
  onapply={(fen) => (position = { fen, label: "position saisie" })}
/>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }
  .row {
    display: grid;
    grid-template-columns: 6.5rem 1fr;
    align-items: center;
    gap: var(--space-3);
  }
  .row > label:first-child,
  .row > .label {
    color: var(--text-secondary);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  input[type="text"],
  select {
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  input[type="text"]:focus-visible,
  select:focus-visible {
    border-color: var(--focus-ring);
    outline: 1px solid var(--focus-ring);
    outline-offset: 0;
  }
  input[aria-invalid="true"] {
    border-color: var(--danger);
  }
  .row > select {
    justify-self: start;
    min-width: 14rem;
  }
  .short {
    width: 7.5rem;
  }
  .num {
    width: 5rem;
  }
  .hint {
    overflow: hidden;
    font-size: var(--text-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: var(--text-muted);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-primary);
  }
  .error {
    margin: 0 0 0 calc(6.5rem + var(--space-3));
    color: var(--danger);
    font-size: var(--text-xs);
  }
  .position {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
    white-space: nowrap;
  }
  .foot {
    margin-top: var(--space-1);
  }
  .eco {
    position: relative;
  }
  .picker {
    height: var(--control-h-sm);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
    cursor: pointer;
  }
  .picker:hover {
    background: var(--bg-hover);
  }
  .eco-grid {
    position: absolute;
    z-index: 10;
    top: calc(100% + 4px);
    left: 0;
    display: grid;
    grid-template-columns: repeat(11, 2.6rem);
    gap: 2px;
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
  }
  .eco-grid button {
    height: 24px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .eco-grid button:hover {
    border-color: var(--border);
    background: var(--bg-hover);
  }
  .eco-grid button.on {
    background: var(--bg-selected);
  }
  .eco-grid .letter {
    color: var(--accent);
    font-weight: var(--weight-semibold, 600);
  }
  .picker:focus-visible,
  .eco-grid button:focus-visible,
  .link:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }
</style>
