<script lang="ts" module>
  /** Date saisie (« 2025 », « 2025.06 », « 2025.06.01 », « 01/06/2025 »…) au format PGN, `null` si incomprise. */
  export function pgnDate(text: string): string | null {
    const t = text.trim();
    if (!t || /^[?.]*$/.test(t)) return "????.??.??";
    let y: string, m: string | undefined, d: string | undefined;
    let r: RegExpExecArray | null;
    if ((r = /^(\d{4})(?:[.\-/](\d{1,2}|\?\?)(?:[.\-/](\d{1,2}|\?\?))?)?$/.exec(t))) [, y, m, d] = r;
    else if ((r = /^(?:(\d{1,2})[.\-/])?(\d{1,2})[.\-/](\d{4})$/.exec(t))) [, d, m, y] = r;
    else return null;
    const part = (v: string | undefined, max: number) => {
      if (!v || v === "??") return "??";
      const n = Number(v);
      return n >= 1 && n <= max ? String(n).padStart(2, "0") : null;
    };
    const [mm, dd] = [part(m, 12), part(d, 31)];
    if (mm === null || dd === null || (mm === "??" && dd !== "??")) return null;
    return `${y}.${mm}.${dd}`;
  }
</script>

<script lang="ts">
  // Fenêtre En-tête de la partie : joueurs et Elo, tournoi, ronde, lieu, date,
  // résultat, code ECO (vide : déduit des coups). En mode « Enregistrer sous », elle
  // demande aussi la base où enregistrer (existante ou nouvelle).
  import { untrack } from "svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import NameField from "$lib/components/search/NameField.svelte";
  import type { BaseSummary, GameHeader } from "$lib/chess/types";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    open?: boolean;
    header: GameHeader;
    /** Base de la partie (suggestions de noms), s'il y en a une. */
    base: string | null;
    /** Choisir aussi la base où enregistrer (Enregistrer sous, nouvelle partie). */
    chooseBase?: boolean;
    bases?: BaseSummary[];
    title?: string;
    applyLabel?: string;
    /** `target` : base choisie (dossier) ou nom d'une nouvelle base (`create`). */
    onapply: (header: GameHeader, target?: { base: string; create: boolean }) => void | Promise<void>;
  };
  let {
    open = $bindable(false),
    header,
    base,
    chooseBase = false,
    bases = [],
    title,
    applyLabel,
    onapply,
  }: Props = $props();

  const uid = $props.id();
  const NEW = "\u0000nouvelle";

  let white = $state("");
  let black = $state("");
  let whiteElo = $state("");
  let blackElo = $state("");
  let event = $state("");
  let round = $state("");
  let site = $state("");
  let date = $state("");
  let result = $state("*");
  let eco = $state("");
  let target = $state("");
  let newName = $state("");
  let submitted = $state(false);
  let busy = $state(false);
  let failure = $state("");

  const known = (s: string) => (s && s !== "?" ? s : "");

  // Formulaire rempli à chaque ouverture, d'après l'en-tête actuel.
  $effect(() => {
    if (open) untrack(fill);
  });
  function fill() {
    const h = header;
    // Partie hors base : son nom provisoire (« Nouvelle partie ») n'est pas un joueur.
    white = h.id < 0 ? "" : known(h.white);
    black = known(h.black);
    whiteElo = h.whiteElo ? String(h.whiteElo) : "";
    blackElo = h.blackElo ? String(h.blackElo) : "";
    event = known(h.event);
    round = known(h.round);
    site = known(h.site);
    date = (h.date || "").replace(/^\?{4}\.\?\?\.\?\?$/, "");
    result = h.result || "*";
    eco = h.ecoDeduced ? "" : h.eco;
    target = base && bases.some((b) => b.path === base) ? base : (bases.find((b) => !b.missing)?.path ?? NEW);
    newName = "";
    submitted = false;
    failure = "";
  }

  const elo = (s: string) => (s.trim() ? Number(s.trim()) : 0);
  const errors = $derived({
    elo: [whiteElo, blackElo].some((s) => s.trim() && !(/^\d{1,4}$/.test(s.trim()) && elo(s) <= 3999))
      ? t("dialogs.header.errorElo")
      : "",
    date: pgnDate(date) === null ? t("dialogs.header.errorDate") : "",
    eco: eco.trim() && !/^[A-E]\d\d$/i.test(eco.trim()) ? t("dialogs.header.errorEco") : "",
    base: chooseBase && target === NEW && !newName.trim() ? t("dialogs.newBase.nameRequired") : "",
  });
  const invalid = $derived(Object.values(errors).some(Boolean));

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    submitted = true;
    if (invalid || busy) return;
    const h: GameHeader = {
      ...header,
      white: white.trim(),
      black: black.trim(),
      whiteElo: elo(whiteElo),
      blackElo: elo(blackElo),
      event: event.trim(),
      round: round.trim(),
      site: site.trim(),
      date: pgnDate(date) ?? "????.??.??",
      result,
      eco: eco.trim().toUpperCase() || (header.ecoDeduced ? header.eco : ""),
      ecoDeduced: !eco.trim() && header.ecoDeduced,
    };
    busy = true;
    failure = "";
    try {
      await onapply(h, chooseBase ? { base: target === NEW ? newName.trim() : target, create: target === NEW } : undefined);
      open = false;
    } catch (err) {
      failure = String(err);
    } finally {
      busy = false;
    }
  }

  const suggestBase = $derived(chooseBase && target !== NEW ? target : (base ?? ""));
</script>

<Dialog title={title ?? t("dialogs.header.title")} bind:open width="34rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <form id="{uid}-form" class="form" onsubmit={submit} novalidate>
    {#if chooseBase}
      <div class="row">
        <label for="{uid}-base">{t("dialogs.header.base")}</label>
        <select id="{uid}-base" bind:value={target}>
          {#each bases.filter((b) => !b.missing) as b (b.path)}
            <option value={b.path}>{b.name}</option>
          {/each}
          <option value={NEW}>{t("dialogs.newBase.option")}</option>
        </select>
      </div>
      {#if target === NEW}
        <div class="row">
          <label for="{uid}-newname">{t("dialogs.header.name")}</label>
          <input id="{uid}-newname" type="text" bind:value={newName} placeholder={t("dialogs.newBase.placeholder")} aria-invalid={submitted && !!errors.base} />
        </div>
        {#if submitted && errors.base}<p class="error">{errors.base}</p>{/if}
      {/if}
      <hr />
    {/if}

    <div class="row">
      <label for="{uid}-white">{t("common.white")}</label>
      <div class="line">
        <div class="grow"><NameField base={suggestBase} kind="player" id="{uid}-white" bind:value={white} /></div>
        <input class="num" type="text" inputmode="numeric" bind:value={whiteElo} placeholder={t("dialogs.header.elo")} aria-label={t("dialogs.header.eloWhite")} aria-invalid={submitted && !!errors.elo} />
      </div>
    </div>
    <div class="row">
      <label for="{uid}-black">{t("common.black")}</label>
      <div class="line">
        <div class="grow"><NameField base={suggestBase} kind="player" id="{uid}-black" bind:value={black} /></div>
        <input class="num" type="text" inputmode="numeric" bind:value={blackElo} placeholder={t("dialogs.header.elo")} aria-label={t("dialogs.header.eloBlack")} aria-invalid={submitted && !!errors.elo} />
      </div>
    </div>
    {#if submitted && errors.elo}<p class="error">{errors.elo}</p>{/if}
    <div class="row">
      <label for="{uid}-event">{t("dialogs.header.event")}</label>
      <div class="line">
        <div class="grow"><NameField base={suggestBase} kind="event" id="{uid}-event" bind:value={event} /></div>
        <input class="num" type="text" bind:value={round} placeholder={t("dialogs.header.round")} aria-label={t("dialogs.header.round")} />
      </div>
    </div>
    <div class="row">
      <label for="{uid}-site">{t("dialogs.header.site")}</label>
      <NameField base={suggestBase} kind="site" id="{uid}-site" bind:value={site} />
    </div>
    <div class="row">
      <label for="{uid}-date">{t("dialogs.header.date")}</label>
      <div class="line">
        <input id="{uid}-date" class="short" type="text" bind:value={date} aria-invalid={submitted && !!errors.date} />
        <span class="hint">{t("dialogs.header.dateHint")}</span>
      </div>
    </div>
    {#if submitted && errors.date}<p class="error">{errors.date}</p>{/if}
    <div class="row">
      <label for="{uid}-result">{t("dialogs.header.result")}</label>
      <select id="{uid}-result" bind:value={result}>
        <option value="1-0">1-0</option>
        <option value="1/2-1/2">½-½</option>
        <option value="0-1">0-1</option>
        <option value="*">{t("dialogs.header.resultUnknown")}</option>
      </select>
    </div>
    <div class="row">
      <label for="{uid}-eco">{t("dialogs.header.eco")}</label>
      <div class="line">
        <input
          id="{uid}-eco"
          class="num"
          type="text"
          bind:value={eco}
          placeholder={header.ecoDeduced ? header.eco : ""}
          aria-invalid={submitted && !!errors.eco}
        />
        <span class="hint">{t("dialogs.header.ecoHint")}</span>
      </div>
    </div>
    {#if submitted && errors.eco}<p class="error">{errors.eco}</p>{/if}
    {#if failure}<p class="error failure" role="alert">{failure}</p>{/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="{uid}-form" disabled={busy}>{busy ? t("dialogs.header.saving") : (applyLabel ?? t("common.ok"))}</Button>
  {/snippet}
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }
  .row {
    display: grid;
    grid-template-columns: 5.5rem 1fr;
    align-items: center;
    gap: var(--space-3);
  }
  .row > label:first-child {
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
    width: 8rem;
  }
  .num {
    width: 4.5rem;
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .error {
    margin: 0 0 0 calc(5.5rem + var(--space-3));
    color: var(--danger);
    font-size: var(--text-xs);
  }
  .failure {
    margin-left: 0;
  }
  hr {
    margin: var(--space-1) 0;
    border: 0;
    border-top: 1px solid var(--border-subtle);
  }
</style>
