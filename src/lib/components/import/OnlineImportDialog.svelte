<script lang="ts" module>
  export type OnlineTab = "twic" | "lichess" | "chessCom";
</script>

<script lang="ts">
  // Import depuis Internet : The Week in Chess, ou les parties d'un joueur Lichess ou
  // Chess.com. Formulaire, puis progression (annulable : les lots déjà importés
  // restent), puis bilan. Pendant le téléchargement, la base reste consultable.
  import { tick } from "svelte";
  import {
    cancelOnlineImport,
    createBase,
    getLibrary,
    importPlayer,
    importTwic,
    onIndexProgress,
    openUrl,
    playerProfile,
    twicInfo,
  } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";
  import type {
    BaseSummary,
    IndexProgress,
    OnlinePlayerProfile,
    OnlineProgress,
    OnlineReport,
    OnlineSite,
    PlayerPeriod,
    Speed,
    TwicInfo,
    TwicRange,
  } from "$lib/chess/types";
  import { issueDate, issueForDate, isoDay, parseDay, today } from "$lib/online";
  import { fmt, t, type PlainKey } from "$lib/i18n/index.svelte";

  type Props = {
    /** Appelé à la fin d'un import qui a ajouté des parties. */
    onimported?: (report: OnlineReport) => void;
    /** Tâche en cours, pour la barre d'état ; vide sinon. */
    status?: string;
  };
  let { onimported, status = $bindable("") }: Props = $props();

  type Phase =
    | { kind: "idle" }
    | { kind: "form" }
    | { kind: "running"; progress: OnlineProgress | null; started: number }
    | { kind: "done"; report: OnlineReport }
    | { kind: "failed"; error: string };

  const SPEEDS: Speed[] = ["bullet", "blitz", "rapid", "classical", "correspondence"];
  const speedKey = (s: Speed) => `online.speed.${s}` as PlainKey;

  // --- Choix gardés d'une fois sur l'autre (dans ce navigateur seulement) ---
  const STORE = "chess-db.online-import";
  type Remembered = {
    tab: OnlineTab;
    lichess: string;
    chessCom: string;
    speeds: Speed[];
    ratedOnly: boolean;
    clocks: boolean;
  };
  function recall(): Remembered {
    const fallback: Remembered = { tab: "twic", lichess: "", chessCom: "", speeds: [...SPEEDS], ratedOnly: false, clocks: false };
    try {
      return { ...fallback, ...JSON.parse(localStorage.getItem(STORE) ?? "{}") };
    } catch {
      return fallback;
    }
  }
  function remember() {
    try {
      localStorage.setItem(STORE, JSON.stringify({ tab, lichess: names.lichess, chessCom: names.chessCom, speeds, ratedOnly, clocks }));
    } catch {
      // stockage indisponible : rien de grave
    }
  }

  const saved = recall();
  let phase = $state<Phase>({ kind: "idle" });
  /** Base où l'import en cours (ou le dernier) écrit. */
  let target = $state({ base: "", name: "" });
  let tab = $state<OnlineTab>(saved.tab);
  let dialog: HTMLDialogElement;
  let cancelling = $state(false);

  // --- Base de destination : une base de la liste, ou une nouvelle créée au lancement ---
  const NEW = "\u0000nouvelle";
  let bases = $state<BaseSummary[]>([]);
  let dest = $state(NEW);
  let newName = $state("");
  /** Le nom a été tapé : on ne le remplace plus par le nom proposé. */
  let nameEdited = $state(false);
  let destError = $state("");
  /** Base choisie, ou null pour une nouvelle base (rien n'y est encore importé). */
  const destBase = $derived(dest === NEW ? null : dest);

  async function loadBases() {
    try {
      bases = (await getLibrary()).bases.filter((b) => !b.missing);
    } catch (e) {
      destError = String(e);
    }
    if (dest !== NEW && !bases.some((b) => b.path === dest)) dest = NEW;
  }

  /** Ce qu'affichent les onglets (dernier numéro, dernière partie importée) dépend de la base. */
  function onDestChange() {
    destError = "";
    if (tab === "twic") void loadTwic();
    else if (profileShown) void search();
  }

  /**
   * Ouvre le formulaire, la base `base` choisie (vide : une nouvelle base), sur
   * l'onglet `initial` ou le dernier utilisé. Pendant un import, remontre sa progression.
   */
  export function start(base = "", initial?: OnlineTab) {
    if (phase.kind === "running") {
      dialog.showModal();
      return;
    }
    dest = base || NEW;
    newName = "";
    nameEdited = false;
    destError = "";
    if (initial) tab = initial;
    phase = { kind: "form" };
    info = null;
    infoError = "";
    profile = null;
    profileError = "";
    // Nom proposé tout de suite : l'effet qui le suit ne repasse que s'il change.
    newName = suggestedName;
    dialog.showModal();
    void loadBases().then(() => {
      if (tab === "twic") void loadTwic();
    });
  }

  /** Remontre la boîte masquée pendant un import (clic dans la barre d'état). */
  export function reopen() {
    if (phase.kind !== "idle" && !dialog.open) dialog.showModal();
  }

  /** Ferme la boîte ; pendant un import, la masque seulement (la barre d'état suit l'import,
   * le bilan s'affiche à la fin). */
  function close() {
    dialog.close();
  }
  function onClose() {
    if (phase.kind !== "running") phase = { kind: "idle" };
  }

  function selectTab(next: OnlineTab) {
    if (next === tab) return;
    tab = next;
    profile = null;
    profileError = "";
    if (tab === "twic" && !info) void loadTwic();
    remember();
  }
  function onTabKey(e: KeyboardEvent) {
    const order: OnlineTab[] = ["twic", "lichess", "chessCom"];
    const i = order.indexOf(tab);
    const next = e.key === "ArrowRight" ? order[(i + 1) % 3] : e.key === "ArrowLeft" ? order[(i + 2) % 3] : null;
    if (!next) return;
    e.preventDefault();
    selectTab(next);
    void tick().then(() => document.getElementById(`online-tab-${next}`)?.focus());
  }

  // --- The Week in Chess ---
  let info = $state<TwicInfo | null>(null);
  let infoError = $state("");
  let infoLoading = $state(false);
  type TwicMode = "next" | "latest" | "issue" | "date" | "all";
  let twicMode = $state<TwicMode>("latest");
  let fromIssue = $state(0);
  let fromDate = $state("");

  async function loadTwic() {
    infoLoading = true;
    infoError = "";
    try {
      const i = await twicInfo(destBase);
      info = i;
      twicMode = i.lastImported !== null ? "next" : "latest";
      fromIssue = Math.max(i.first, i.latest - 3);
      fromDate = issueDate(i, Math.max(i.first, i.latest - 3)) ?? today();
    } catch (e) {
      infoError = String(e);
    } finally {
      infoLoading = false;
    }
  }

  const dateIssue = $derived(info && fromDate ? issueForDate(info, fromDate) : null);
  /** Numéros que l'import téléchargera, ou null si le choix est incomplet. */
  const twicPlan = $derived.by((): { range: TwicRange; from: number; to: number } | null => {
    if (!info) return null;
    const to = info.latest;
    switch (twicMode) {
      case "next":
        return info.lastImported === null ? null : { range: { mode: "next" }, from: info.lastImported + 1, to };
      case "latest":
        return { range: { mode: "latest" }, from: to, to };
      case "all":
        return { range: { mode: "all" }, from: info.first, to };
      case "issue": {
        const n = Math.floor(Number(fromIssue));
        return Number.isFinite(n) && n >= info.first && n <= to ? { range: { mode: "from", issue: n }, from: n, to } : null;
      }
      case "date":
        return dateIssue === null ? null : { range: { mode: "from", issue: dateIssue }, from: dateIssue, to };
    }
  });
  const twicCount = $derived(twicPlan ? Math.max(0, twicPlan.to - twicPlan.from + 1) : 0);
  /** Numéros du choix déjà importés dans la base (ils seraient en double). */
  const twicOverlap = $derived.by(() => {
    if (!twicPlan || !info || info.lastImported === null || twicMode === "next") return null;
    const to = Math.min(twicPlan.to, info.lastImported);
    return to >= twicPlan.from ? { from: twicPlan.from, to } : null;
  });

  // --- Joueur Lichess ou Chess.com ---
  const names = $state({ lichess: saved.lichess, chessCom: saved.chessCom });
  let speeds = $state<Speed[]>(saved.speeds.filter((s) => SPEEDS.includes(s)));
  let ratedOnly = $state(saved.ratedOnly);
  let clocks = $state(saved.clocks);
  let profile = $state<OnlinePlayerProfile | null>(null);
  let profileError = $state("");
  let searching = $state(false);
  type PlayerMode = "next" | "all" | "since";
  let playerMode = $state<PlayerMode>("all");
  let sinceDate = $state("");

  const site = $derived<OnlineSite | null>(tab === "twic" ? null : tab);

  async function search(e?: SubmitEvent) {
    e?.preventDefault();
    if (!site) return;
    const name = names[site].trim();
    if (!name) return;
    searching = true;
    profileError = "";
    profile = null;
    try {
      const p = await playerProfile(destBase, site, name);
      profile = p;
      playerMode = p.lastImported !== null ? "next" : "all";
      sinceDate = isoDay(Date.now() - 365 * 86_400_000);
      remember();
    } catch (err) {
      profileError = String(err);
    } finally {
      searching = false;
    }
  }

  // Le profil affiché ne vaut que pour le pseudo saisi.
  const profileShown = $derived(
    profile && site && profile.site === site && profile.username.toLowerCase() === names[site].trim().toLowerCase() ? profile : null,
  );
  const playerPeriod = $derived.by((): PlayerPeriod | null => {
    if (!profileShown) return null;
    if (playerMode === "next") return profileShown.lastImported === null ? null : { mode: "next" };
    if (playerMode === "since") return parseDay(sinceDate) === null ? null : { mode: "since", date: sinceDate };
    return { mode: "all" };
  });
  /** Parties attendues (toutes, cadences cochées) d'après la fiche, pour l'estimation Lichess. */
  const expectedGames = $derived(
    profileShown ? profileShown.speeds.filter((s) => speeds.includes(s.speed)).reduce((n, s) => n + s.games, 0) : 0,
  );

  /** Nom proposé pour une nouvelle base : la source, et le pseudo pour un joueur. */
  const suggestedName = $derived.by(() => {
    if (tab === "twic") return "The Week in Chess";
    const who = profileShown?.username ?? (site ? names[site].trim() : "");
    const siteName = tab === "lichess" ? "Lichess" : "Chess.com";
    return who ? `${siteName} ${who}` : siteName;
  });
  $effect(() => {
    if (dest === NEW && !nameEdited) newName = suggestedName;
  });

  function toggleSpeed(s: Speed, on: boolean) {
    speeds = on ? SPEEDS.filter((x) => x === s || speeds.includes(x)) : speeds.filter((x) => x !== s);
    remember();
  }

  // --- Import ---
  const canImport = $derived(
    phase.kind === "form" &&
      (dest !== NEW || !!newName.trim()) &&
      (tab === "twic" ? twicCount > 0 : !!playerPeriod && speeds.length > 0),
  );

  async function run() {
    if (!canImport) return;
    remember();
    // Nouvelle base : créée maintenant ; un nom déjà pris laisse le formulaire ouvert.
    if (dest === NEW) {
      try {
        const b = await createBase(newName.trim());
        await loadBases();
        dest = b.path;
        target = { base: b.path, name: b.name };
      } catch (e) {
        destError = String(e);
        return;
      }
    } else {
      target = { base: dest, name: bases.find((b) => b.path === dest)?.name ?? "" };
    }
    phase = { kind: "running", progress: null, started: Date.now() };
    cancelling = false;
    indexing = null;
    const onProgress = (p: OnlineProgress) => {
      if (phase.kind === "running") phase = { ...phase, progress: p };
    };
    try {
      const report =
        tab === "twic" && twicPlan
          ? await importTwic(target.base, twicPlan.range, onProgress, settings.autoIndex)
          : await importPlayer(
              target.base,
              {
                site: site!,
                username: profileShown!.username,
                period: playerPeriod!,
                speeds: speeds.length === SPEEDS.length ? [] : speeds,
                ratedOnly,
                clocks,
              },
              onProgress,
              settings.autoIndex,
            );
      phase = { kind: "done", report };
      if (report.games > 0) onimported?.(report);
      if (!dialog.open) dialog.showModal();
    } catch (e) {
      phase = { kind: "failed", error: String(e) };
      if (!dialog.open) dialog.showModal();
    }
  }

  async function stop() {
    cancelling = true;
    await cancelOnlineImport(target.base);
  }

  function again() {
    phase = { kind: "form" };
    profile = null;
    void loadBases().then(() => {
      if (tab === "twic") void loadTwic();
    });
  }

  // Index des positions des nouvelles parties, à la fin.
  let indexing = $state<IndexProgress | null>(null);
  $effect(() => {
    const off = onIndexProgress((p) => {
      if (phase.kind === "running" && p.base === target.base) indexing = p.finished ? null : p;
    });
    return () => void off.then((f) => f());
  });

  // Temps écoulé, mis à jour chaque seconde pendant l'import.
  let now = $state(Date.now());
  $effect(() => {
    if (phase.kind !== "running") return;
    const id = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(id);
  });

  function duration(ms: number) {
    const s = Math.max(1, Math.round(ms / 1000));
    if (s < 60) return t("dialogs.duration.seconds", { s });
    if (s < 3600) return t("dialogs.duration.minutes", { m: Math.floor(s / 60), s: String(s % 60).padStart(2, "0") });
    return `${Math.floor(s / 3600)} h ${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}`;
  }
  const day = (iso: string) => fmt(new Date(`${iso}T12:00:00Z`), { dateStyle: "long", timeZone: "UTC" });
  const dayMs = (ms: number) => fmt(new Date(ms), { dateStyle: "long" });
  function size(bytes: number) {
    return bytes >= 1 << 20 ? `${fmt(bytes / (1 << 20), { maximumFractionDigits: 1 })} Mo` : `${fmt(Math.ceil(bytes / 1024))} Ko`;
  }

  const running = $derived(phase.kind === "running" ? phase : null);
  const share = $derived.by(() => {
    const p = running?.progress;
    if (!p || p.total === 0) return null;
    if (p.stage === "indexing") return indexing ? indexing.done / Math.max(1, indexing.total) : null;
    const inLot = p.stage === "downloading" && p.bytesTotal ? (p.bytes / p.bytesTotal) * 0.9 : p.stage === "importing" ? 0.95 : 0;
    return Math.min(1, (Math.max(0, p.current - 1) + inLot) / p.total);
  });
  const indexPct = $derived(indexing ? Math.floor((indexing.done * 100) / Math.max(1, indexing.total)) : null);
  function stageText(p: OnlineProgress | null): string {
    if (!p || p.stage === "listing") return t("online.stage.listing");
    switch (p.stage) {
      case "downloading":
        return p.bytes > 0
          ? t("online.stage.downloadingBytes", { label: p.label, size: size(p.bytes) })
          : t("online.stage.downloading", { label: p.label });
      case "waiting":
        return t("online.stage.waiting", { seconds: p.waitSeconds });
      case "importing":
        return t("online.stage.importing", { label: p.label });
      case "indexing":
        return indexPct === null ? t("online.stage.indexing") : t("online.stage.indexingPercent", { percent: indexPct });
    }
  }

  $effect(() => {
    const p = running?.progress;
    status = running
      ? p && p.total > 0 && p.label
        ? t("online.status.step", { label: p.label, current: p.current, total: p.total })
        : t("online.status", { label: p?.label || "…" })
      : "";
  });

  const doneTitle = $derived(
    phase.kind === "done"
      ? phase.report.error
        ? t("online.done.interrupted")
        : phase.report.cancelled
          ? t("online.done.cancelled")
          : t("online.done.finished")
      : "",
  );
  const example = $derived(tab === "chessCom" ? "Hikaru" : "DrNykterstein");
</script>

<dialog bind:this={dialog} class="online" aria-labelledby="online-title" onclose={onClose}>
  {#if phase.kind === "form"}
    <h2 id="online-title">{t("online.title")}</h2>
    <div class="dest">
      <label for="online-dest">{t("online.dest.label")}</label>
      <select id="online-dest" bind:value={dest} onchange={onDestChange}>
        {#each bases as b (b.path)}
          <option value={b.path}>{b.name} ({b.games ? t("common.games", { count: b.games }) : t("dialogs.copy.empty")})</option>
        {/each}
        <option value={NEW}>{t("dialogs.newBase.option")}</option>
      </select>
      {#if dest === NEW}
        <input
          class="new-name"
          bind:value={newName}
          oninput={() => (nameEdited = true)}
          placeholder={t("dialogs.newBase.placeholder")}
          aria-label={t("dialogs.newBase.placeholder")}
          spellcheck="false"
          maxlength="100"
        />
      {/if}
    </div>
    {#if destError}<p class="problem" role="alert">{destError}</p>{/if}
    <div class="tabs" role="tablist" aria-label={t("online.tabs")} tabindex="-1" onkeydown={onTabKey}>
      {#each ["twic", "lichess", "chessCom"] as const as id (id)}
        <button
          type="button"
          role="tab"
          id="online-tab-{id}"
          aria-controls="online-panel"
          aria-selected={tab === id}
          tabindex={tab === id ? 0 : -1}
          class:active={tab === id}
          onclick={() => selectTab(id)}>{t(`online.tab.${id}`)}</button
        >
      {/each}
    </div>

    <div class="panel" id="online-panel" role="tabpanel" aria-labelledby="online-tab-{tab}">
      {#if tab === "twic"}
        <p class="muted">{t("online.twic.intro")}</p>
        {#if infoLoading}
          <p class="muted"><span class="spinner" aria-hidden="true"></span>{t("online.loading")}</p>
        {:else if infoError}
          <p class="problem" role="alert">{infoError}</p>
          <div><Button variant="secondary" onclick={loadTwic}>{t("online.retry")}</Button></div>
        {:else if info}
          {@const latestDate = issueDate(info, info.latest)}
          {@const latestListed = info.issues.some((i) => i.number === info?.latest && i.date)}
          <div class="facts">
            <p>
              {latestDate && latestListed
                ? t("online.twic.latest", { issue: info.latest, date: day(latestDate) })
                : t("online.twic.latestNoDate", { issue: info.latest })}
            </p>
            <p class="muted">
              {info.lastImported !== null ? t("online.twic.inBase", { issue: info.lastImported }) : t("online.twic.notInBase")}
            </p>
          </div>
          <fieldset class="choices">
            <legend class="visually-hidden">{t("online.player.period")}</legend>
            <label class:disabled={info.lastImported === null}>
              <input type="radio" bind:group={twicMode} value="next" disabled={info.lastImported === null} />
              <span>
                {t("online.twic.next")}
                <small class="muted"
                  >({info.lastImported === null
                    ? t("online.twic.nextNone")
                    : info.lastImported >= info.latest
                      ? t("online.twic.upToDate")
                      : t("online.twic.nextRange", { from: info.lastImported + 1, to: info.latest })})</small
                >
              </span>
            </label>
            <label>
              <input type="radio" bind:group={twicMode} value="latest" />
              <span>{t("online.twic.latestOnly")} <small class="muted">({t("online.twic.issue", { issue: info.latest })})</small></span>
            </label>
            <label>
              <input type="radio" bind:group={twicMode} value="issue" />
              <span class="inline">
                {t("online.twic.fromIssue")}
                <input
                  class="issue tabular"
                  type="number"
                  min={info.first}
                  max={info.latest}
                  bind:value={fromIssue}
                  onfocus={() => (twicMode = "issue")}
                  aria-label={t("online.twic.fromIssue")}
                />
              </span>
            </label>
            <label>
              <input type="radio" bind:group={twicMode} value="date" />
              <span class="inline">
                {t("online.twic.fromDate")}
                <input type="date" bind:value={fromDate} min="2012-07-01" max={today()} onfocus={() => (twicMode = "date")} aria-label={t("online.twic.fromDate")} />
                {#if dateIssue !== null}
                  {@const d = issueDate(info, dateIssue)}
                  {@const exact = info.issues.some((i) => i.number === dateIssue && i.date)}
                  <small class="muted"
                    >({d
                      ? t(exact ? "online.twic.dateIssue" : "online.twic.dateIssueAbout", { issue: dateIssue, date: day(d) })
                           : t("online.twic.issue", { issue: dateIssue })})</small
                  >
                {/if}
              </span>
            </label>
            <label>
              <input type="radio" bind:group={twicMode} value="all" />
              <span>{t("online.twic.all")} <small class="muted">({t("online.twic.allHint", { first: info.first, latest: info.latest })})</small></span>
            </label>
          </fieldset>
          <p class="summary" aria-live="polite">
            {twicPlan && twicCount > 0
              ? t("online.twic.summary", { count: twicCount, from: twicPlan.from, to: twicPlan.to, time: duration(twicCount * 1500) })
              : t("online.twic.nothing")}
          </p>
          {#if twicOverlap}
            <p class="warn-text">{t("online.twic.overlap", { from: twicOverlap.from, to: twicOverlap.to })}</p>
          {/if}
        {/if}
      {:else if site}
        <form class="lookup" onsubmit={search}>
          <label for="online-user">{t("online.player.username")}</label>
          <input
            id="online-user"
            bind:value={names[site]}
            placeholder={t("online.player.placeholder", { example })}
            spellcheck="false"
            autocomplete="off"
            maxlength="30"
          />
          <Button type="submit" variant={profileShown ? "secondary" : "primary"} disabled={!names[site].trim() || searching}>
            {t("online.player.search")}
          </Button>
        </form>
        {#if searching}
          <p class="muted"><span class="spinner" aria-hidden="true"></span>{t("online.loading")}</p>
        {:else if profileError}
          <p class="problem" role="alert">{profileError}</p>
        {:else if profileShown}
          {@const p = profileShown}
          <div class="card">
            <div class="who">
              {#if p.title}<span class="title-badge">{p.title}</span>{/if}
              <strong>{p.username}</strong>
              {#if p.closed}<span class="closed">{t("online.player.closed")}</span>{/if}
              <button type="button" class="link" onclick={() => openUrl(p.url)}>{t("online.player.page")}</button>
            </div>
            {#if p.created}<p class="muted small">{t("online.player.joined", { date: dayMs(p.created) })}</p>{/if}
            <table class="speeds tabular">
              <thead>
                <tr><th scope="col">{t("online.player.speed")}</th><th scope="col">{t("online.player.games")}</th><th scope="col">{t("online.player.rating")}</th></tr>
              </thead>
              <tbody>
                {#each p.speeds as s (s.speed)}
                  <tr class:empty={s.games === 0}>
                    <th scope="row">{t(speedKey(s.speed))}</th>
                    <td>{fmt(s.games)}</td>
                    <td>{s.rating ?? "–"}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
            <p class="muted small">
              {p.lastImported !== null ? t("online.player.inBase", { date: dayMs(p.lastImported) }) : t("online.player.notInBase")}
            </p>
          </div>

          <fieldset class="choices">
            <legend>{t("online.player.period")}</legend>
            <label class:disabled={p.lastImported === null}>
              <input type="radio" bind:group={playerMode} value="next" disabled={p.lastImported === null} />
              <span>{t("online.player.next")}</span>
            </label>
            <label>
              <input type="radio" bind:group={playerMode} value="all" />
              <span>{t("online.player.all")}</span>
            </label>
            <label>
              <input type="radio" bind:group={playerMode} value="since" />
              <span class="inline">
                {t("online.player.since")}
                <input type="date" bind:value={sinceDate} max={today()} onfocus={() => (playerMode = "since")} aria-label={t("online.player.since")} />
              </span>
            </label>
          </fieldset>

          <fieldset class="choices row">
            <legend>{t("online.player.speeds")}</legend>
            {#each SPEEDS as s (s)}
              <label title={site === "chessCom" && s === "classical" ? t("online.player.chessComClassical") : undefined}>
                <input type="checkbox" checked={speeds.includes(s)} onchange={(e) => toggleSpeed(s, e.currentTarget.checked)} />
                <span>{t(speedKey(s))}</span>
              </label>
            {/each}
          </fieldset>
          <div class="checks">
            <label><input type="checkbox" bind:checked={ratedOnly} onchange={remember} /> {t("online.player.ratedOnly")}</label>
            <label><input type="checkbox" bind:checked={clocks} onchange={remember} /> {t("online.player.clocks")}</label>
          </div>
          <p class="muted small">
            {t("online.player.duplicates")}
            {t("online.player.variants")}
            {#if site === "lichess" && playerMode === "all" && expectedGames > 200}
              {t("online.player.lichessTime", { count: expectedGames, time: duration((expectedGames / 20) * 1000) })}
            {:else if site === "chessCom"}
              {t("online.player.chessComTime")}
            {/if}
          </p>
        {:else}
          <p class="muted">{t("online.player.searchFirst")}</p>
        {/if}
      {/if}
    </div>
    <div class="actions">
      <Button variant="primary" onclick={run} disabled={!canImport}>{t("online.import")}</Button>
      <Button variant="secondary" onclick={close}>{t("common.close")}</Button>
    </div>
  {:else if phase.kind === "running"}
    {@const p = phase.progress}
    <h2 id="online-title">{t("online.running.title")}</h2>
    {#if target.name}<p class="muted">{t("online.running.into", { name: target.name })}</p>{/if}
    <ProgressBar value={share} label={t("online.running.title")} />
    <p aria-live="polite">
      {stageText(p)}
      {#if p && p.total > 0 && p.stage !== "indexing"}<span class="muted tabular"> · {t("online.running.step", { current: p.current, total: p.total })}</span>{/if}
    </p>
    <dl class="figures tabular">
      <dt>{t("online.running.games")}</dt>
      <dd>{fmt(p?.games ?? 0)}</dd>
      <dt>{t("online.running.elapsed")}</dt>
      <dd>{duration(now - phase.started)}</dd>
    </dl>
    <p class="muted small">{t("online.running.browse")}</p>
    <div class="actions">
      <Button variant="secondary" onclick={close}>{t("online.hide")}</Button>
      <Button variant="secondary" onclick={stop} disabled={cancelling || p?.stage === "indexing"}>
        {cancelling ? t("online.cancelling") : t("online.cancel")}
      </Button>
    </div>
  {:else if phase.kind === "done"}
    {@const r = phase.report}
    <h2 id="online-title">{doneTitle}</h2>
    {#if r.games > 0}
      <p>{t("online.done.games", { count: r.games, time: duration(r.elapsedMs) })}</p>
    {:else if !r.cancelled && !r.error}
      <p>{t("online.done.upToDate")}</p>
    {:else}
      <p>{t("online.done.none")}</p>
    {/if}
    {#if r.skipped > 0}<p class="muted">{t("online.done.skipped", { count: r.skipped })}</p>{/if}
    {#if r.gamesWithErrors > 0}<p class="muted">{t("online.done.errors", { count: r.gamesWithErrors })}</p>{/if}
    {#if r.error}<p class="problem">{r.error}</p>{/if}
    {#if r.error || r.cancelled}<p class="muted">{t("online.done.resume")}</p>{/if}
    <div class="actions">
      <Button variant="secondary" onclick={again}>{t("online.done.again")}</Button>
      <Button variant="primary" onclick={close}>{t("common.close")}</Button>
    </div>
  {:else if phase.kind === "failed"}
    <h2 id="online-title">{t("online.failed")}</h2>
    <p class="problem" role="alert">{phase.error}</p>
    <p class="muted">{t("online.failed.notModified")}</p>
    <div class="actions">
      <Button variant="secondary" onclick={() => (phase = { kind: "form" })}>{t("online.back")}</Button>
      <Button variant="primary" onclick={close}>{t("common.close")}</Button>
    </div>
  {/if}
</dialog>

<style>
  .online {
    width: min(34rem, calc(100vw - 2 * var(--space-4)));
    max-height: calc(100vh - 2 * var(--space-6));
    padding: var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: var(--shadow-lg);
    overflow-y: auto;
  }
  .online[open] {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .online::backdrop {
    background: var(--overlay);
  }
  h2 {
    font-size: var(--text-lg);
    overflow-wrap: anywhere;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: var(--text-xs);
  }
  .tabs {
    display: flex;
    gap: var(--space-0-5);
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    height: 30px;
    margin-bottom: -1px;
    padding: 0 var(--space-3);
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: none;
    color: var(--text-secondary);
    font: inherit;
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--text-primary);
  }
  .tabs button.active {
    border-color: var(--border);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-weight: var(--weight-semibold);
  }
  .dest {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .dest select {
    flex: 1;
    min-width: 10rem;
  }
  .dest .new-name {
    flex: 1 1 100%;
  }
  .dest select,
  .dest .new-name {
    height: 28px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 16rem;
  }
  .facts {
    display: flex;
    flex-direction: column;
    gap: var(--space-0-5);
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  legend {
    margin-bottom: var(--space-1);
    padding: 0;
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }
  .choices.row {
    flex-direction: row;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
  }
  .choices label,
  .checks label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    cursor: pointer;
  }
  .choices label.disabled {
    color: var(--text-muted);
    cursor: default;
  }
  .inline {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  input[type="number"],
  input[type="date"],
  .lookup input {
    height: 28px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  .issue {
    width: 6rem;
  }
  .checks {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .summary {
    font-weight: var(--weight-medium);
  }
  .warn-text {
    color: var(--warning);
  }
  .problem {
    color: var(--danger);
    overflow-wrap: anywhere;
  }
  .lookup {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .lookup input {
    flex: 1;
    min-width: 0;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .who {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .title-badge {
    padding: 0 var(--space-1);
    border-radius: var(--radius-sm);
    background: var(--warning);
    color: var(--bg-app);
    font-size: var(--text-xs);
    font-weight: var(--weight-bold);
  }
  .closed {
    color: var(--danger);
    font-size: var(--text-xs);
  }
  .link {
    margin-left: auto;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
    text-decoration: underline;
  }
  .speeds {
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .speeds th,
  .speeds td {
    padding: var(--space-0-5) var(--space-2);
    text-align: right;
  }
  .speeds th:first-child {
    text-align: left;
    font-weight: normal;
  }
  .speeds thead th {
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: normal;
  }
  .speeds tr.empty {
    color: var(--text-secondary);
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
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>
