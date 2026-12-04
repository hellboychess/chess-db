<script lang="ts">
  // Fenêtre Base : deux onglets, Parties (la liste des parties de la base) et
  // Joueurs (liste des joueurs ; pour le joueur choisi, ses tournois et ses
  // parties). Sur le côté, un aperçu de la partie sélectionnée dans l'onglet
  // affiché (ligne principale, à la molette ou aux petits boutons).
  // Le clavier reste aux listes (↑ ↓ Page↑ Page↓ Origine Fin) ; Entrée ou un
  // double-clic ouvrent la partie dans une nouvelle fenêtre.
  // Recherche de position : la position de l'aperçu, une position saisie, ou celle
  // d'une fenêtre Partie ; la liste ne garde que les parties qui l'atteignent.
  // Recherche multi-critères (F3) : joueurs, tournoi, lieu, résultat, dates, Elo,
  // ECO, longueur, position ; une barre résume les filtres actifs et leur score.
  // Plusieurs parties se sélectionnent (Maj+clic, Ctrl+clic, Ctrl+A) pour les supprimer,
  // les copier (Ctrl+C : PGN dans le presse-papiers de Windows) ou les exporter en PGN ;
  // Ctrl+V colle à la fin de la base les parties copiées ou un PGN copié ailleurs.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import GameList, { type MenuTarget } from "$lib/components/games/GameList.svelte";
  import PreviewPanel from "$lib/components/game/PreviewPanel.svelte";
  import PlayerList from "$lib/components/players/PlayerList.svelte";
  import PlayerPanel from "$lib/components/players/PlayerPanel.svelte";
  import TournamentList from "$lib/components/tournaments/TournamentList.svelte";
  import ImportDialog from "$lib/components/import/ImportDialog.svelte";
  import OnlineImportDialog from "$lib/components/import/OnlineImportDialog.svelte";
  import MenuBar, { type Menu, type MenuItem } from "$lib/components/shell/MenuBar.svelte";
  import { windowMenu } from "$lib/windowMenu.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import SetupDialog from "$lib/components/shell/SetupDialog.svelte";
  import MaintenanceDialog from "$lib/components/shell/MaintenanceDialog.svelte";
  import DuplicatesDialog from "$lib/components/shell/DuplicatesDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import ContextMenu from "$lib/components/ui/ContextMenu.svelte";
  import CopyToBaseDialog from "$lib/components/games/CopyToBaseDialog.svelte";
  import ReviewDialog from "$lib/components/game/ReviewDialog.svelte";
  import EnginesDialog from "$lib/components/game/EnginesDialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import ToolButton from "$lib/components/ui/ToolButton.svelte";
  import { formatDuration } from "$lib/review";
  import type { AiLevel, BaseAiEvent, BaseReviewEvent, EngineConfig, ReviewEstimate, ReviewSettings } from "$lib/chess/types";
  import {
    aiEstimateBase,
    baseReviewEstimate,
    listEngines,
    onBaseAi,
    onBaseReview,
    startBaseAi,
    startBaseReview,
    stopReview,
    backupBase,
    buildPositionIndex,
    copyGames,
    exportGames,
    getDatabaseInfo,
    getGame,
    inTauri,
    onBaseChanged,
    onBaseSearch,
    onIndexProgress,
    onMaintenanceProgress,
    openGameWindow,
    pasteGames,
    pickBackupSaveFile,
    pickSaveFile,
    setSelectionDeleted,
    setWindowTitle,
    showHome,
    suggestedBackupPath,
    windowParams,
    clipboardBasePath,
    fillClipboardBase,
    openBaseWindow,
    printGames,
  } from "$lib/api";
  import { persistedLayout } from "$lib/layout.svelte";
  import { diagramWidthCm, rowHeight, settings } from "$lib/settings.svelte";
  import type {
    ClipboardSource,
    DatabaseInfo,
    Game,
    GameHeader,
    GameQuery,
    GameSelection,
    PlayerRow,
    ResultScore,
    TournamentRow,
  } from "$lib/chess/types";
  import { onPositionSearch, takePositionSearch } from "$lib/positionSearch";
  import SearchDialog from "$lib/components/search/SearchDialog.svelte";
  import { describe, isFiltered, rememberSearch, withoutFilters, type SearchCriteria } from "$lib/search";
  import { writePlayerReport } from "$lib/report";
  import { fmt, t, tParts, type PlainKey } from "$lib/i18n/index.svelte";

  type Tab = "games" | "players" | "tournaments";
  const TABS: Tab[] = ["games", "players", "tournaments"];
  const defaults = {
    previewWidth: 340,
    showPreview: true,
    tab: "games" as string,
    playersWidth: 400,
    tournamentsWidth: 680,
    eventsHeight: 200,
  };
  const layout = persistedLayout("base", defaults);

  // --- Base affichée ---
  let base = $state("");
  let info = $state<DatabaseInfo | null>(null);
  // Titre de la fenêtre : nom de la base et nombre de parties, dans la langue en vigueur.
  $effect(() => {
    if (info) setWindowTitle(`${info.name} — ${t("common.games", { count: info.games })}`);
  });
  let infoError = $state("");
  let query = $state<GameQuery>({
    player: "",
    white: "",
    black: "",
    event: "",
    annotated: false,
    outcome: null,
    position: null,
    sort: "id",
    descending: false,
  });
  let total = $state<number | null>(null);
  const filtered = $derived(isFiltered(query));
  // Parties supprimées montrées (barrées) ou masquées : réglage de l'affichage, pas un filtre.
  $effect(() => {
    const hide = settings.hideDeleted;
    if (!!query.hideDeleted !== hide) query = { ...query, hideDeleted: hide };
  });

  async function loadInfo() {
    if (!base) return;
    try {
      info = await getDatabaseInfo(base);
      infoError = "";
    } catch (e) {
      infoError = String(e);
    }
  }

  onMount(() => {
    windowParams<{ base: string | null; search?: Partial<GameQuery> | null }>().then((p) => {
      if (!p?.base) {
        infoError = t("base.error.noBase");
        return;
      }
      base = p.base;
      // Fenêtre ouverte par un lien chessdb://games (rapport sur un joueur).
      if (p.search) showGames(p.search);
      loadInfo().then(() => {
        // Index absent ou périmé : construction en arrière-plan (rattrapage), sauf si
        // l'utilisateur l'a désactivée dans les Paramètres.
        if (settings.autoIndex && info && info.games > 0 && !info.positionIndex) ensureIndex();
        const req = takePositionSearch(base);
        if (req) searchPosition(req.fen, req.label);
      });
    });
    const stopLinks = onBaseSearch(showGames);
    const stopRequests = onPositionSearch(
      () => base,
      (req) => searchPosition(req.fen, req.label),
    );
    const stopProgress = onIndexProgress((p) => {
      if (p.base !== base) return;
      indexStatus = p.finished ? "" : t("base.status.indexing", { percent: Math.floor((p.done * 100) / Math.max(1, p.total)) });
    });
    const stopMaintenance = onMaintenanceProgress((p) => {
      if (p.key !== base) return;
      const step = MAINTENANCE_STEPS[p.step] ?? "base.maintenance.title";
      maintenanceStatus = p.finished
        ? ""
        : t("base.status.maintenance", { step: t(step), percent: Math.floor((p.done * 100) / Math.max(1, p.total)) });
    });
    const stop = onBaseChanged((changed) => {
      if (changed === base) {
        loadInfo();
        previewVersion++;
        list?.refresh();
        playerList?.refresh();
        playerPanel?.refresh();
        tournamentList?.refresh();
        tournamentGames?.refresh();
      }
    });
    return () => {
      void stop.then((f) => f());
      void stopProgress.then((f) => f());
      void stopMaintenance.then((f) => f());
      void stopLinks.then((f) => f());
      stopRequests();
    };
  });

  const clearFilters = () => (query = withoutFilters(query));

  /**
   * Onglet Parties filtré sur ces critères seulement (menu d'un joueur, lien d'un rapport) ;
   * les noms entre guillemets sont exacts.
   */
  function showGames(criteria: Partial<GameQuery>) {
    showTab("games");
    query = { ...withoutFilters(query), position: null, ...criteria };
    list?.focus();
  }
  /** Guillemets : nom exact (« Wang, Yu » ne prend pas « Wang, Yue »). */
  const exactName = (name: string) => `"${name}"`;

  // --- Rapport sur un joueur (HTML ouvert dans le navigateur) ---
  async function playerReport(player: { id: number } | { name: string }, name: string) {
    if (!base || busy) return;
    task = t("base.status.report", { name });
    try {
      const path = await writePlayerReport(base, info?.name ?? "", player);
      say(t("base.flash.reportSaved", { file: path.split(/[\\/]/).pop() ?? path }));
    } catch (e) {
      alert(t("base.alert.reportFailed"), e);
    } finally {
      task = "";
    }
  }
  let playerMenu = $state<{ x: number; y: number; row: PlayerRow } | null>(null);
  // Les menus se ferment AVANT d'exécuter l'entrée choisie (ContextMenu.choose) : les
  // entrées gardent la ligne reçue en paramètre, jamais `playerMenu.row`, nul à ce moment
  // (un {@const} relu après la fermeture échoue dans l'exe, pas dans l'aperçu).
  const playerMenuEntries = (row: PlayerRow): MenuItem[] => [
    { label: t("base.ctx.showWhite"), run: () => showGames({ white: exactName(row.name) }) },
    { label: t("base.ctx.showBlack"), run: () => showGames({ black: exactName(row.name) }) },
    "separator",
    { label: t("base.ctx.report"), run: () => void playerReport({ id: row.id }, row.name), disabled: busy },
  ];
  const tournamentMenuEntries = (row: TournamentRow): MenuItem[] => [
    {
      label: t("base.ctx.clipTournamentRow", { name: tournamentLabel(row) }),
      run: () => void sendToClipboard({ kind: "tournament", key: row.key }),
      disabled: busy,
    },
  ];

  // --- Recherche multi-critères ---
  let searchOpen = $state(false);
  const OUTCOME_LABELS = { win: "base.outcome.win", loss: "base.outcome.loss", draw: "base.outcome.draw" } as const;
  /** Résumé des filtres actifs (barre de recherche). */
  const summary = $derived.by(() => {
    const parts: string[] = [];
    const p = query.player?.trim();
    if (p)
      parts.push(
        query.outcome
          ? t("base.summary.playerOutcome", { name: p, outcome: t(OUTCOME_LABELS[query.outcome]) })
          : t("base.summary.player", { name: p }),
      );
    return [...parts, ...describe(query, positionLabel)];
  });

  async function applySearch(criteria: SearchCriteria, label: string) {
    showTab("games");
    if (criteria.position && !info?.positionIndex) {
      await ensureIndex();
      if (!info?.positionIndex) return;
    }
    positionLabel = label;
    query = { ...query, ...criteria };
    rememberSearch(query, label);
    list?.focus();
  }

  // --- Recherche de position ---
  let indexStatus = $state("");
  let indexError = $state("");
  let indexing: Promise<void> | null = null;
  let positionLabel = $state("");
  let score = $state<ResultScore | null>(null);
  let previewPosition = $state<{ fen: string; label: string } | null>(null);
  let setupOpen = $state(false);
  let maintenanceOpen = $state(false);
  let duplicatesOpen = $state(false);
  /** Compactage, copie de sauvegarde ou restauration en cours (barre d'état). */
  let maintenanceStatus = $state("");
  const MAINTENANCE_STEPS: Record<string, PlainKey> = {
    backup: "base.maintenance.backup",
    copy: "base.maintenance.copy",
    index: "base.maintenance.index",
    restore: "base.maintenance.restore",
  };

  /** Fichier › Copie de sauvegarde : un fichier daté, dans le dossier Sauvegardes par défaut. */
  async function backupNow() {
    if (!base || busy) return;
    const path = await pickBackupSaveFile(await suggestedBackupPath(info?.name ?? "Base"));
    if (!path) return;
    task = t("base.status.backingUp");
    try {
      await backupBase(base, path);
      say(t("base.flash.backupSaved", { file: path.split(/[\\/]/).pop() ?? path }));
    } catch (e) {
      alert(t("base.alert.backupFailed"), e);
    } finally {
      task = "";
    }
  }

  /** Construit l'index des positions s'il manque (la liste reste consultable pendant ce temps). */
  function ensureIndex(): Promise<void> {
    indexing ??= (async () => {
      indexError = "";
      if (!indexStatus) indexStatus = t("base.status.indexing", { percent: 0 });
      try {
        await buildPositionIndex(base);
        await loadInfo();
        // L'aperçu relit sa partie (ouverture désormais reconnue).
        previewVersion++;
      } catch (e) {
        indexError = String(e);
      } finally {
        indexStatus = "";
        indexing = null;
      }
    })();
    return indexing;
  }

  async function searchPosition(fen: string, label: string) {
    showTab("games");
    if (!info?.positionIndex) {
      await ensureIndex();
      if (!info?.positionIndex) return;
    }
    positionLabel = label;
    query = { ...query, position: fen };
    list?.focus();
  }

  const searchPreview = () => previewPosition && searchPosition(previewPosition.fen, previewPosition.label);
  const clearPosition = () => (query = { ...query, position: null });

  const share = (n: number, s: ResultScore) => {
    const all = s.whiteWins + s.draws + s.blackWins;
    return all ? Math.round((n * 100) / all) : 0;
  };
  /** Score des Blancs, nulles comptées pour moitié (parties sans résultat exclues). */
  const whiteScore = (s: ResultScore) => {
    const all = s.whiteWins + s.draws + s.blackWins;
    return all ? Math.round(((s.whiteWins + s.draws / 2) * 100) / all) : 0;
  };

  // --- Import ---
  let importer: ImportDialog;
  let task = $state("");
  let onlineImporter: OnlineImportDialog;
  /** Import depuis Internet en cours (barre d'état ; un clic rouvre sa fenêtre). */
  let onlineTask = $state("");

  // --- Onglets ---
  const tab = $derived<Tab>(TABS.includes(layout.value.tab as Tab) ? (layout.value.tab as Tab) : "games");
  const gamesTab = $derived(tab === "games");
  const playersTab = $derived(tab === "players");
  const tournamentsTab = $derived(tab === "tournaments");
  // Les onglets Joueurs et Tournois ne sont construits qu'à leur première ouverture
  // (statistiques calculées à ce moment).
  let playersVisited = $state(false);
  let tournamentsVisited = $state(false);
  $effect(() => {
    if (playersTab) playersVisited = true;
    if (tournamentsTab) tournamentsVisited = true;
  });
  const showTab = (t: Tab) => (layout.value.tab = t);

  /** Flèches gauche / droite entre les onglets (motif ARIA « tabs »). */
  function tabKey(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const next = TABS[(TABS.indexOf(tab) + (e.key === "ArrowRight" ? 1 : TABS.length - 1)) % TABS.length];
    showTab(next);
    document.getElementById(`tab-${next}`)?.focus();
  }

  // --- Onglet Tournois ---
  let tournamentList = $state<TournamentList>();
  let tournamentGames = $state<GameList>();
  let tournament = $state.raw<TournamentRow | null>(null);
  let tournamentQuery = $state<GameQuery>({ sort: "date" });
  let tournamentTimer: ReturnType<typeof setTimeout> | undefined;
  function onSelectTournament(t: TournamentRow) {
    clearTimeout(tournamentTimer);
    // Petite attente : en maintenant ↓ dans la liste, seul le dernier tournoi est chargé.
    tournamentTimer = setTimeout(() => {
      const same = tournament && tournament.key.event === t.key.event && tournament.key.edition === t.key.edition;
      if (!same) {
        tournament = t;
        selections.tournaments = null;
        tournamentQuery = { ...tournamentQuery, tournament: t.key };
      }
    }, 60);
  }
  $effect(() => {
    const hide = settings.hideDeleted;
    if (!!tournamentQuery.hideDeleted !== hide) tournamentQuery = { ...tournamentQuery, hideDeleted: hide };
  });
  /** Dates d'un tournoi, du premier au dernier jour connus (JJ.MM.AAAA). */
  function tournamentDates(t: TournamentRow): string {
    const d = (s: string) =>
      s
        .split(".")
        .filter((p) => p && !p.includes("?"))
        .reverse()
        .join(".");
    const [a, b] = [d(t.firstDate), d(t.lastDate)];
    return a && b && a !== b ? `${a} – ${b}` : a || b;
  }
  /** Nom d'un tournoi avec son année, sauf si le nom la contient déjà (« Rilton Cup 2022-23 »). */
  function tournamentLabel(t: TournamentRow): string {
    const first = Number(t.year.slice(0, 4));
    const years = t.year.includes("/") ? [first, first + 1] : [first];
    return !t.year || years.some((y) => t.name.includes(String(y))) ? t.name : `${t.name} ${t.year}`;
  }
  let tournamentMenu = $state<{ x: number; y: number; row: TournamentRow } | null>(null);

  // --- Base temporaire « Presse-papiers » ---
  let clipboardPath = $state("");
  onMount(() => {
    clipboardBasePath()
      .then((p) => (clipboardPath = p))
      .catch(() => {});
  });
  const isClipboard = $derived(!!base && !!clipboardPath && base === clipboardPath);
  /** Remplace le contenu du presse-papiers (tournoi, joueur) et ouvre sa fenêtre. */
  async function sendToClipboard(source: ClipboardSource) {
    if (!base || busy) return;
    task = t("base.status.sendingClipboard");
    try {
      const r = await fillClipboardBase(base, source);
      task = "";
      if (r.path !== base) say(t("base.flash.sentToClipboard", { count: r.games }));
      await openBaseWindow(r.path);
    } catch (e) {
      alert(t("base.alert.clipboardFailed"), e);
    } finally {
      task = "";
    }
  }
  /** Presse-papiers : toutes ses parties copiées dans une base choisie ou nouvelle. */
  function saveClipboardAs() {
    copyToSel = { query: { hideDeleted: true }, ranges: null };
    copyToWhat = info ? t("base.what.clipboard", { count: info.games }) : t("base.what.clipboardAll");
    copyToOpen = true;
  }

  // --- Onglet Joueurs ---
  let playerList = $state<PlayerList>();
  let playerPanel = $state<PlayerPanel>();
  let player = $state.raw<PlayerRow | null>(null);
  let playerTimer: ReturnType<typeof setTimeout> | undefined;
  function onSelectPlayer(p: PlayerRow) {
    clearTimeout(playerTimer);
    // Petite attente : en maintenant ↓ dans la liste, seul le dernier joueur est chargé.
    playerTimer = setTimeout(() => {
      if (player?.id !== p.id) {
        player = p;
        selections.players = null;
      }
    }, 60);
  }

  // --- Aperçu de la partie sélectionnée (celle de l'onglet affiché) ---
  type Selection = { id: number; index: number };
  let list = $state<GameList>();
  let selections = $state<Record<Tab, Selection | null>>({ games: null, players: null, tournaments: null });
  const selection = $derived(selections[tab]);
  /** En-tête de la partie sélectionnée dans l'onglet Parties (supprimée ou non). */
  let selectedHeader = $state.raw<GameHeader | null>(null);
  const onSelect = (t: Tab) => (id: number, index: number, header?: GameHeader) => {
    selections[t] = { id, index };
    if (t === "games") selectedHeader = header ?? null;
  };

  // --- Suppression (Suppr) : les parties restent barrées jusqu'au compactage ---
  /** Lignes sélectionnées dans la liste des parties. */
  let selectedCount = $state(0);
  let alertTitle = $state("");
  let alertText = $state("");
  let alertOpen = $state(false);
  function alert(title: string, e: unknown) {
    alertTitle = title;
    alertText = String(e);
    alertOpen = true;
  }
  async function setDeleted(sel: GameSelection, deleted: boolean) {
    if (!base) return;
    try {
      const n = await setSelectionDeleted(base, sel, deleted);
      list?.refresh();
      previewVersion++;
      if (n > 1) say(deleted ? t("base.flash.deleted", { count: n }) : t("base.flash.restored", { count: n }));
    } catch (e) {
      alert(t("base.alert.deleteFailed"), e);
    }
  }

  // --- Copier, coller, exporter ---
  let flash = $state("");
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string) {
    flash = text;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flash = ""), 4000);
  }
  const busy = $derived(!!task);
  const pct = (p: { done: number; total: number }) => Math.floor((p.done * 100) / Math.max(1, p.total));

  /** Parties sélectionnées dans la liste de l'onglet affiché (Parties, ou parties du joueur). */
  function activeSelection(): GameSelection | null {
    const active = playersTab ? playerPanel : tournamentsTab ? tournamentGames : list;
    return active?.getSelection() ?? null;
  }
  /** Nombre de parties d'une sélection (toute la liste : `total`). */
  const countOf = (sel: GameSelection | null) =>
    !sel ? 0 : sel.ranges ? sel.ranges.reduce((n, [a, b]) => n + Math.max(0, b - a), 0) : (total ?? 0);

  /** Ctrl+C : les parties sélectionnées, en PGN dans le presse-papiers de Windows. */
  async function copySelection() {
    const sel = activeSelection();
    if (!base || !sel || busy) return;
    const n = countOf(sel);
    task = n > 1 ? t("base.status.copyingGames", { count: n }) : t("base.status.copying");
    try {
      const r = await copyGames(base, sel);
      say(r.pgn ? t("base.flash.copiedPgn", { count: r.games }) : t("base.flash.copiedTooBig", { count: r.games }));
    } catch (e) {
      alert(t("base.alert.copyFailed"), e);
    } finally {
      task = "";
    }
  }

  /** Ctrl+V : les parties du presse-papiers, ajoutées à la fin de la base. */
  async function paste() {
    if (!base || busy) return;
    task = t("base.status.pasting");
    try {
      const r = await pasteGames(
        base,
        (p) => {
          if (p.finished) {
            task = "";
            say(t("base.flash.pasted", { count: p.done }));
          } else if (p.total > 2000) task = t("base.status.pastingPercent", { percent: pct(p) });
        },
        settings.autoIndex,
      );
      // La liste est aussi relue à l'évènement « base changée » (autres fenêtres).
      loadInfo();
      list?.refresh();
      if (r.gamesWithErrors > 0)
        alert(
          t("base.alert.pastedErrorsTitle"),
          t("base.alert.pastedErrors", { count: r.games, bad: t("base.alert.badGames", { count: r.gamesWithErrors }) }),
        );
    } catch (e) {
      alert(t("base.alert.pasteFailed"), e);
    } finally {
      task = "";
    }
  }

  const fileName = (s: string) => `${s.replace(/[\\/:*?"<>|]+/g, " ").trim() || t("base.file.games")}.pgn`;

  /** Exporte en PGN la sélection, la liste affichée (`all`) ou toute la base (`base`). */
  async function exportPgn(what: "selection" | "list" | "base") {
    if (!base || busy) return;
    const sel = what === "selection" ? activeSelection() : what === "list" ? list?.getAll() : null;
    if (what !== "base" && !sel) return;
    const name = info?.name ?? t("base.file.games");
    const suggested =
      what === "base" ? name : what === "list" ? t("base.file.search", { name }) : t("base.file.selection", { name });
    const path = await pickSaveFile(
      what === "base" ? t("base.export.base") : what === "list" ? t("base.export.list") : t("base.export.selection"),
      fileName(suggested),
    );
    if (!path) return;
    task = t("base.status.exporting");
    try {
      const r = await exportGames(base, sel ?? null, path, (p) => {
        if (!p.finished) task = t("base.status.exportingPercent", { percent: pct(p) });
      });
      const file = path.split(/[\\/]/).pop() ?? path;
      say(t("base.flash.exported", { count: r.games, file }));
    } catch (e) {
      alert(t("base.alert.exportFailed"), e);
    } finally {
      task = "";
    }
  }

  // --- Imprimer en PDF : un petit dialogue (titre, sous-titre), puis le fichier ---
  let printOpen = $state(false);
  let printSel = $state.raw<GameSelection | null>(null);
  let printTitle = $state("");
  let printSubtitle = $state("");
  let printError = $state("");
  function openPrint(what: "selection" | "list" | "base") {
    if (!base || busy) return;
    const sel = what === "selection" ? activeSelection() : what === "list" ? (list?.getAll() ?? null) : null;
    if (what !== "base" && (!sel || countOf(sel) === 0)) return;
    printSel = sel;
    printTitle = info?.name ?? "";
    printSubtitle = "";
    printError = "";
    printOpen = true;
  }
  async function doPrint(e?: Event) {
    e?.preventDefault();
    if (!base || busy) return;
    if (!printTitle.trim()) {
      printError = t("dialogs.print.titleRequired");
      return;
    }
    const path = await pickSaveFile(t("dialogs.print.saveTitle"), fileName(printTitle).replace(/\.pgn$/, ".pdf"), "pdf");
    if (!path) return;
    printOpen = false;
    task = t("dialogs.print.status");
    try {
      const r = await printGames(
        { base, selection: printSel, title: printTitle.trim(), subtitle: printSubtitle.trim() || undefined, diagramWidthCm: diagramWidthCm(settings), pagePerGame: settings.printLayout === "perPage", figurineFont: settings.printFigurines },
        path,
        (p) => {
          if (!p.finished) task = t("dialogs.print.percent", { percent: pct(p) });
        },
      );
      say(t("dialogs.print.done", { count: r.games, file: path.split(/[\\/]/).pop() ?? path }));
    } catch (e) {
      alert(t("dialogs.print.failed"), e);
    } finally {
      task = "";
    }
  }
  let preview = $state.raw<Game | null>(null);
  let previewError = $state("");
  // Augmenté quand la base change (import, index des positions construit) : la partie
  // affichée est relue, sinon elle garderait par exemple un en-tête sans ouverture.
  let previewVersion = $state(0);
  let loadedVersion = -1;
  let request = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const sel = selection;
    const version = previewVersion;
    clearTimeout(timer);
    const n = ++request;
    if (!sel) {
      preview = null;
      previewError = "";
      return;
    }
    if (preview?.header.id === sel.id && loadedVersion === version) return;
    // Petite attente : en maintenant ↓ dans la liste, seule la dernière partie est chargée.
    timer = setTimeout(async () => {
      try {
        const g = await getGame(base, sel.id);
        if (n === request) {
          preview = g;
          loadedVersion = version;
          previewError = "";
        }
      } catch (e) {
        if (n === request) previewError = String(e);
      }
    }, 60);
  });
  $effect(() => {
    if (total === 0) selections.games = null;
  });
  const previewMessage = $derived(
    previewError
      ? t("base.preview.readError", { error: previewError })
      : playersTab || tournamentsTab
        ? !(playersTab ? player : tournament)
          ? playersTab
            ? t("base.preview.chooseGame")
            : t("base.preview.chooseTournament")
          : !preview
            ? t("common.loading")
            : ""
        : total === 0
          ? filtered
            ? t("base.preview.noMatch")
            : t("base.preview.empty")
          : !preview
            ? t("common.loading")
            : "",
  );

  const openGame = (id: number) => openGameWindow({ base, id });

  // --- Dialogues et menus ---
  let settingsOpen = $state(false);
  let helpOpen = $state(false);
  let menubar: MenuBar;
  let search = $state<HTMLInputElement>();
  function focusSearch() {
    if (playersTab) {
      playerList?.focusFilter();
    } else if (tournamentsTab) {
      tournamentList?.focusFilter();
    } else {
      search?.focus();
      search?.select();
    }
  }

  async function closeWindow() {
    if (!inTauri) return goto("/");
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }

  // --- Analyse d'une sélection ou de toute la base par un moteur (étape 25) ---
  // Chaque partie analysée est remplacée dans la base par sa version annotée (signes,
  // commentaire « Erreur. Cc3 était meilleur. », ligne du moteur en variante) et son
  // analyse est enregistrée (courbe et bilan dans la fenêtre Partie).
  let engines = $state<EngineConfig[]>([]);
  let enginesOpen = $state(false);
  let reviewOpen = $state(false);
  let reviewSel = $state.raw<GameSelection | null>(null);
  let reviewWhat = $state("");
  let reviewEstimate = $state.raw<ReviewEstimate | null>(null);
  let baseReview = $state.raw<BaseReviewEvent | null>(null);
  let reviewStarted = $state(false);
  // Commentaires de l'IA sur la même sélection : demandés avec l'analyse, lancés quand le moteur a fini
  // (ou tout de suite s'il n'y a rien à analyser).
  let aiAsk = $state.raw<{ level: AiLevel; redo: boolean } | null>(null);
  let aiStarted = $state(false);
  let baseAi = $state.raw<BaseAiEvent | null>(null);
  const engineRunning = $derived(reviewStarted && !baseReview?.finished);
  const aiRunning = $derived(aiStarted && !baseAi?.finished);
  const reviewRunning = $derived(engineRunning || aiAsk !== null || aiRunning);
  let stopAskOpen = $state(false);

  /** `sel` : parties choisies ; `null` : toute la base. */
  async function openReview(sel: GameSelection | null) {
    if (!base || reviewRunning) return;
    const n = sel ? countOf(sel) : (info?.games ?? 0);
    if (sel && n === 0) return;
    reviewSel = sel;
    reviewWhat = sel ? t("base.what.selectedGames", { count: n }) : t("base.what.wholeBase");
    reviewEstimate = null;
    reviewOpen = true;
    listEngines()
      .then((l) => (engines = l))
      .catch(() => {});
    try {
      reviewEstimate = await baseReviewEstimate(base, sel);
    } catch (e) {
      reviewOpen = false;
      alert(t("base.alert.reviewFailed"), e);
    }
  }

  async function startReview(s: ReviewSettings, workers: number, redo: boolean, ai: AiLevel | null, aiRedo: boolean) {
    if (!base) return;
    const e = reviewEstimate;
    const toAnalyse = e ? (redo ? e.games : e.games - e.upToDate) : 1;
    if (ai && toAnalyse === 0) return void startAi(ai, aiRedo);
    baseReview = null;
    reviewStarted = true;
    aiAsk = ai ? { level: ai, redo: aiRedo } : null;
    try {
      await startBaseReview(base, reviewSel, s, workers, redo);
    } catch (e) {
      reviewStarted = false;
      aiAsk = null;
      alert(t("base.alert.reviewFailed"), e);
    }
  }

  async function startAi(level: AiLevel, redo: boolean) {
    if (!base) return;
    baseAi = null;
    aiStarted = true;
    aiAsk = null;
    try {
      await startBaseAi(base, reviewSel, level, redo);
    } catch (e) {
      aiStarted = false;
      alert(t("base.alert.aiFailed"), e);
    }
  }

  const AI_STOPPED = {
    auth: "base.ai.stopped.auth",
    rateLimit: "base.ai.stopped.rateLimit",
    notInstalled: "base.ai.stopped.notInstalled",
  } as const;

  onMount(() => {
    const stop = onBaseReview((ev) => {
      baseReview = ev;
      if (!ev.finished) return;
      reviewStarted = false;
      list?.refresh();
      previewVersion++;
      const done = ev.done ? t("base.review.done", { count: ev.done }) : t("base.review.doneNone");
      const result = ev.failed
        ? t("base.review.withFailed", { done, failed: t("base.review.failed", { count: ev.failed }) })
        : done;
      if (ev.error && !ev.cancelled)
        alert(t("base.alert.reviewInterruptedTitle"), t("base.alert.reviewInterrupted", { error: ev.error, result }));
      else if (ev.error && ev.failed) alert(t("base.alert.reviewPartialTitle"), t("base.alert.reviewPartial", { result, error: ev.error }));
      say(t(ev.cancelled ? "base.flash.reviewStopped" : "base.flash.reviewDone", { result }));
      // Le moteur a fini : les commentaires de l'IA, sauf arrêt ou analyse interrompue.
      const next = aiAsk;
      if (next && !ev.cancelled && !(ev.error && !ev.failed)) void startAi(next.level, next.redo);
      else aiAsk = null;
    });
    return () => void stop.then((f) => f());
  });

  onMount(() => {
    const stop = onBaseAi((ev) => {
      baseAi = ev;
      if (!ev.finished) return;
      aiStarted = false;
      list?.refresh();
      previewVersion++;
      const commented = ev.done - ev.skipped - ev.failed;
      const result = [
        commented > 0 ? t("base.ai.done", { count: commented }) : t("base.ai.doneNone"),
        ev.written ? t("base.ai.written", { count: ev.written }) : "",
        ev.skipped ? t("base.ai.skipped", { count: ev.skipped }) : "",
        ev.failed ? t("base.ai.failed", { count: ev.failed }) : "",
        ev.dropped ? t("base.ai.dropped", { count: ev.dropped }) : "",
      ]
        .filter(Boolean)
        .join(", ");
      if (ev.stoppedBy)
        alert(
          t("base.alert.aiStoppedTitle"),
          t("base.alert.aiStopped", { reason: t(AI_STOPPED[ev.stoppedBy], { done: t("common.games", { count: ev.done }) }), error: ev.error ?? "", result }),
        );
      else if (ev.error && ev.failed) alert(t("base.alert.aiPartialTitle"), t("base.alert.aiPartial", { result, error: ev.error }));
      say(t(ev.cancelled || ev.stoppedBy ? "base.flash.aiStopped" : "base.flash.aiDone", { result }));
    });
    return () => void stop.then((f) => f());
  });

  const reviewStatus = $derived.by(() => {
    if (aiRunning || (!engineRunning && aiAsk !== null)) {
      const a = baseAi;
      return t("base.status.ai", { done: fmt(a?.done ?? 0), total: t("common.games", { count: a?.total ?? (reviewSel ? countOf(reviewSel) : (info?.games ?? 0)) }) });
    }
    const ev = baseReview;
    if (!reviewRunning) return "";
    if (!ev) return t("base.status.reviewStarting");
    const left = ev.pliesDone > 0 ? (ev.elapsedMs / ev.pliesDone) * (ev.plies - ev.pliesDone) : 0;
    const counts = { done: fmt(ev.done), total: t("common.games", { count: ev.total }) };
    return left > 0
      ? t("base.status.reviewLeft", { ...counts, left: formatDuration(left) })
      : t("base.status.review", counts);
  });

  // Fermer la fenêtre pendant l'analyse : la question d'abord.
  let closingForReview = false;
  onMount(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) =>
        getCurrentWindow().onCloseRequested((e) => {
          if (closingForReview || !reviewRunning) return;
          e.preventDefault();
          stopAskOpen = true;
        }),
      )
      .then((f) => (gone ? f() : (unlisten = f)));
    return () => {
      gone = true;
      unlisten?.();
    };
  });
  async function stopAndClose() {
    stopAskOpen = false;
    closingForReview = true;
    await stopReview();
    await closeWindow();
  }

  // --- Menu contextuel des listes de parties ---
  let gameMenu = $state<{ x: number; y: number; target?: MenuTarget } | null>(null);
  let copyToOpen = $state(false);
  let copyToSel = $state.raw<GameSelection | null>(null);
  let copyToWhat = $state("");
  function openCopyTo() {
    const sel = activeSelection();
    if (!sel) return;
    const n = countOf(sel);
    copyToSel = sel;
    copyToWhat = t("base.what.selectedGames", { count: n });
    copyToOpen = true;
  }
  const gameMenuEntries = $derived.by((): MenuItem[] => {
    const n = gameMenu ? countOf(activeSelection()) : 0;
    const header = gamesTab ? selectedHeader : null;
    // Clic droit sur un nom : ses parties (joueur, avec les deux couleurs) ou celles du
    // tournoi, envoyées dans le presse-papiers. Touche Menu : les trois.
    const target = gameMenu?.target;
    const known = (s: string) => !!s && s !== "?";
    const clip: MenuItem[] = [];
    if (target && known(target.header.event) && (target.column === "event" || target.column === null)) {
      clip.push({
        label: t("base.ctx.clipTournament", { name: target.header.event }),
        run: () => void sendToClipboard({ kind: "tournamentOf", game: target.header.id }),
        disabled: busy,
      });
    }
    const reports: MenuItem[] = [];
    for (const white of [true, false]) {
      const name = white ? target?.header.white : target?.header.black;
      if (target && name && known(name) && (target.column === (white ? "white" : "black") || target.column === null)) {
        clip.push({
          label: t("base.ctx.clipPlayer", { name }),
          run: () => void sendToClipboard({ kind: "playerOf", game: target.header.id, white }),
          disabled: busy,
        });
        reports.push({ label: t("base.ctx.reportOn", { name }), run: () => void playerReport({ name }, name), disabled: busy });
      }
    }
    clip.push(...reports);
    return [
      ...(clip.length ? ([...clip, "separator"] as MenuItem[]) : []),
      { label: t("base.game.open"), shortcut: t("base.key.enter"), run: () => selection && openGame(selection.id), disabled: !selection },
      "separator",
      { label: t("base.game.copy", { count: n }), shortcut: gamesTab ? "Ctrl+C" : undefined, run: () => void copySelection(), disabled: busy || n === 0 },
      ...(!gamesTab ? [] : [{ label: t("base.game.paste"), shortcut: "Ctrl+V", run: () => void paste(), disabled: busy || !base }]),
      { label: t("base.game.copyTo", { count: n }), run: openCopyTo, disabled: busy || n === 0 },
      { label: t("base.game.export", { count: n }), run: () => void exportPgn("selection"), disabled: busy || n === 0 },
      { label: t("dialogs.print.menuCount", { count: n }), run: () => openPrint("selection"), disabled: busy || n === 0 },
      {
        label: t("base.game.review", { count: n }),
        run: () => void openReview(activeSelection()),
        disabled: reviewRunning || n === 0,
      },
      ...(header
        ? ([
            "separator",
            {
              label: t(header.deleted ? "base.game.restore" : "base.game.delete", { count: n }),
              shortcut: t("base.key.delete"),
              run: () => list?.deleteSelection(),
              disabled: busy,
            },
          ] as MenuItem[])
        : []),
    ];
  });

  const menus: Menu[] = $derived([
    {
      label: t("base.menu.title.file"),
      items: [
        { label: t("base.menu.file.home"), run: showHome },
        { label: t("base.menu.file.import"), shortcut: "Ctrl+I", run: () => importer.start(base, info?.name), disabled: !!task || !base },
        { label: t("base.menu.file.importOnline"), run: () => onlineImporter.start(base), disabled: !base },
        "separator",
        {
          label: t("base.menu.file.exportSelection", { count: selectedCount }),
          run: () => void exportPgn("selection"),
          disabled: busy || !base || !gamesTab || selectedCount === 0,
        },
        { label: t("base.menu.file.exportList"), run: () => void exportPgn("list"), disabled: busy || !base || !gamesTab || !filtered || !total },
        { label: t("base.menu.file.exportBase"), run: () => void exportPgn("base"), disabled: busy || !base || !info?.games },
        {
          label: t("dialogs.print.menuCount", { count: selectedCount }),
          run: () => openPrint("selection"),
          disabled: busy || !base || !gamesTab || selectedCount === 0,
        },
        "separator",
        { label: t("base.menu.file.backup"), run: () => void backupNow(), disabled: busy || !base },
        { label: t("base.menu.file.maintenance"), run: () => (maintenanceOpen = true), disabled: !base },
        { label: t("base.menu.file.duplicates"), run: () => (duplicatesOpen = true), disabled: busy || !base || !info?.games },
        "separator",
        { label: t("base.menu.file.settings"), shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
        "separator",
        { label: t("base.menu.file.close"), shortcut: "Ctrl+W", run: closeWindow },
      ],
    },
    {
      label: t("base.menu.title.edit"),
      items: [
        {
          label: t("base.game.copy", { count: selectedCount }),
          shortcut: "Ctrl+C",
          run: () => void copySelection(),
          disabled: busy || !gamesTab || selectedCount === 0,
        },
        { label: t("base.game.paste"), shortcut: "Ctrl+V", run: () => void paste(), disabled: busy || !base },
        { label: t("base.menu.edit.selectAll"), shortcut: "Ctrl+A", run: () => list?.selectAll(), disabled: !gamesTab || !total },
        "separator",
        { label: t("base.menu.edit.search"), shortcut: "F3", run: () => (searchOpen = true), disabled: !base },
        { label: t("base.menu.edit.searchPlayer"), shortcut: "Ctrl+F", run: focusSearch },
        "separator",
        {
          label: t("base.menu.edit.searchPosition"),
          shortcut: t("base.key.ctrlShiftF"),
          run: searchPreview,
          disabled: !previewPosition || !layout.value.showPreview,
        },
        { label: t("base.menu.edit.setupPosition"), shortcut: "Ctrl+E", run: () => (setupOpen = true) },
        { label: t("base.menu.edit.clearPosition"), run: clearPosition, disabled: !query.position },
        "separator",
        { label: t("base.menu.edit.clearFilters"), run: clearFilters, disabled: !filtered || !gamesTab },
      ],
    },
    {
      label: t("base.menu.title.game"),
      items: [
        { label: t("base.game.open"), shortcut: t("base.key.enter"), run: () => selection && openGame(selection.id), disabled: !selection },
        { label: t("base.menu.game.newGame"), shortcut: "Ctrl+N", run: () => openGameWindow({}) },
        "separator",
        {
          label: t(selectedHeader?.deleted ? "base.game.restore" : "base.game.delete", { count: selectedCount }),
          shortcut: t("base.key.delete"),
          run: () => list?.deleteSelection(),
          disabled: !selectedHeader || !gamesTab,
        },
      ],
    },
    {
      label: t("base.menu.title.engines"),
      items: [
        {
          label: t("base.menu.engines.analyseSelection", { count: selectedCount }),
          run: () => void openReview(activeSelection()),
          disabled: reviewRunning || !base || selectedCount === 0,
        },
        { label: t("base.menu.engines.analyseBase"), run: () => void openReview(null), disabled: reviewRunning || !base || !info?.games },
        { label: t("base.menu.engines.stop"), run: () => void stopReview(), disabled: !reviewRunning },
        "separator",
        { label: t("base.menu.engines.manage"), run: () => (enginesOpen = true) },
      ],
    },
    {
      label: t("base.menu.title.view"),
      items: [
        { label: t("base.tab.games"), shortcut: "Ctrl+1", run: () => showTab("games"), checked: gamesTab },
        { label: t("base.tab.players"), shortcut: "Ctrl+2", run: () => showTab("players"), checked: playersTab },
        { label: t("base.tab.tournaments"), shortcut: "Ctrl+3", run: () => showTab("tournaments"), checked: tournamentsTab },
        "separator",
        { label: t("base.menu.view.preview"), run: () => (layout.value.showPreview = !layout.value.showPreview), checked: layout.value.showPreview },
        { label: t("base.menu.view.hideDeleted"), run: () => (settings.hideDeleted = !settings.hideDeleted), checked: settings.hideDeleted },
        {
          label: t("base.menu.view.comfortable"),
          run: () => (settings.listDensity = settings.listDensity === "compact" ? "comfortable" : "compact"),
          checked: settings.listDensity === "comfortable",
        },
        {
          label: t("base.menu.view.lightTheme"),
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        { label: t("base.menu.view.resetLayout"), run: layout.reset },
      ],
    },
    windowMenu(),
    {
      label: t("base.menu.title.help"),
      items: [{ label: t("base.menu.help.shortcuts"), shortcut: "F1", run: () => (helpOpen = true) }],
    },
  ]);

  /** Du texte est sélectionné dans la page : Ctrl+C le copie, lui. */
  const textSelected = () => !!window.getSelection()?.toString();

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const combo = (ctrl ? "Ctrl+" : "") + e.key;
    const actions: Record<string, () => void> = {
      "Ctrl+i": () => !task && base && importer.start(base, info?.name),
      "Ctrl+n": () => openGameWindow({}),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+f": () => (e.shiftKey ? searchPreview() : focusSearch()),
      // Ctrl+Maj+F (la lettre arrive en majuscule) ; Verr. Maj. seul garde Ctrl+F.
      "Ctrl+F": () => (e.shiftKey ? searchPreview() : focusSearch()),
      "Ctrl+e": () => (setupOpen = true),
      "Ctrl+1": () => showTab("games"),
      "Ctrl+2": () => showTab("players"),
      "Ctrl+3": () => showTab("tournaments"),
      "Ctrl+w": closeWindow,
      // Hors des champs de saisie, qui gardent leur copier-coller.
      ...(t?.closest("input, textarea, select") || !gamesTab || textSelected()
        ? {}
        : {
            "Ctrl+c": () => void copySelection(),
            "Ctrl+C": () => void copySelection(),
            "Ctrl+a": () => list?.selectAll(),
          }),
      ...(t?.closest("input, textarea, select") ? {} : { "Ctrl+v": () => void paste(), "Ctrl+V": () => void paste() }),
      F1: () => (helpOpen = true),
      F3: () => base && (searchOpen = true),
      F10: () => menubar.focusMenu(),
    };
    if (actions[combo]) {
      e.preventDefault();
      actions[combo]();
    } else if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
    } else if (e.key === "Escape" && t?.closest("input")) {
      if (playersTab) playerList?.focus();
      else if (tournamentsTab) tournamentList?.focus();
      else list?.focus();
    }
  }

  // --- Disposition ---
  let bodyW = $state(0);
  const previewMax = $derived(Math.max(240, Math.min(560, bodyW - 520)));
  const previewW = $derived(Math.max(240, Math.min(layout.value.previewWidth, previewMax)));
  let tabW = $state(0);
  const playersMax = $derived(Math.max(260, Math.min(640, tabW - 360)));
  const playersW = $derived(Math.max(260, Math.min(layout.value.playersWidth, playersMax)));
  let tournamentsTabW = $state(0);
  const tournamentsMax = $derived(Math.max(320, Math.min(1000, tournamentsTabW - 360)));
  const tournamentsW = $derived(Math.max(320, Math.min(layout.value.tournamentsWidth, tournamentsMax)));
</script>

<svelte:window onkeydown={onKeydown} />

<div class="window">
  <header class="window-top">
    <MenuBar bind:this={menubar} {menus} />
    <div class="toolbar" role="toolbar" aria-label={t("base.toolbar.label")}>
      <ToolButton icon="home" label={t("base.menu.file.home")} text="wide" title={t("base.toolbar.homeTitle")} onclick={showHome} />
      <ToolButton
        icon="import"
        label={t("base.menu.file.import")}
        short={t("base.toolbar.import")}
        text="wide"
        shortcut="Ctrl+I"
        disabled={!!task || !base}
        onclick={() => importer.start(base, info?.name)}
      />
      <ToolButton
        icon="globe"
        label={t("base.menu.file.importOnline")}
        short={t("base.toolbar.importOnline")}
        text="wide"
        disabled={!base}
        onclick={() => onlineImporter.start(base)}
      />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton
        icon="open"
        label={t("base.game.open")}
        text="wide"
        shortcut={t("base.key.enter")}
        title={t("base.toolbar.openTitle")}
        disabled={!selection}
        onclick={() => selection && openGame(selection.id)}
      />
      <ToolButton icon="newGame" label={t("base.menu.game.newGame")} text shortcut="Ctrl+N" title={t("base.toolbar.newGameTitle")} onclick={() => openGameWindow({})} />

      {#if gamesTab}
        <span class="tool-sep" aria-hidden="true"></span>
        <ToolButton
          icon="copy"
          label={t("base.game.copy", { count: selectedCount })}
          shortcut="Ctrl+C"
          disabled={busy || selectedCount === 0}
          onclick={() => void copySelection()}
        />
        <ToolButton icon="paste" label={t("base.game.paste")} shortcut="Ctrl+V" disabled={busy || !base} onclick={() => void paste()} />
        <ToolButton icon="copyTo" label={t("base.toolbar.copyTo")} disabled={busy || selectedCount === 0} onclick={openCopyTo} />
        <ToolButton
          icon="export"
          label={t("base.toolbar.exportSelection")}
          disabled={busy || selectedCount === 0}
          onclick={() => void exportPgn("selection")}
        />
        <ToolButton
          icon="review"
          label={t("base.game.review", { count: selectedCount })}
          disabled={reviewRunning || !base || selectedCount === 0}
          onclick={() => void openReview(activeSelection())}
        />
        <ToolButton
          icon="trash"
          label={t(selectedHeader?.deleted ? "base.toolbar.restoreSelection" : "base.toolbar.deleteSelection")}
          shortcut={t("base.key.delete")}
          disabled={busy || !selectedHeader}
          onclick={() => list?.deleteSelection()}
        />
        <span class="tool-sep" aria-hidden="true"></span>

        <label class="searchbox">
          <span class="visually-hidden">{t("base.menu.edit.searchPlayer")}</span>
          <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
          <input bind:this={search} type="search" placeholder={t("base.toolbar.searchPlaceholder")} bind:value={query.player} spellcheck="false" autocomplete="off" />
        </label>
        <select
          class="outcome"
          bind:value={query.outcome}
          disabled={!query.player?.trim()}
          aria-label={t("base.toolbar.outcome")}
          title={query.player?.trim() ? t("base.toolbar.outcome") : t("base.toolbar.outcomeFirst")}
        >
          <option value={null}>{t("base.option.allGames")}</option>
          <option value="win">{t("base.option.winsOnly")}</option>
          <option value="loss">{t("base.option.lossesOnly")}</option>
          <option value="draw">{t("base.option.drawsOnly")}</option>
        </select>
        <ToolButton
          icon="filter"
          label={t("base.toolbar.search")}
          text="wide"
          shortcut="F3"
          title={t("base.toolbar.searchTitle")}
          disabled={!base}
          onclick={() => (searchOpen = true)}
        />
        <ToolButton
          icon="fen"
          label={t("base.toolbar.position")}
          text="wide"
          shortcut={t("base.key.ctrlShiftF")}
          title={t("base.toolbar.positionTitle")}
          disabled={!previewPosition || !layout.value.showPreview}
          onclick={searchPreview}
        />
        <ToolButton
          icon="board"
          label={t("base.toolbar.setup")}
          short={t("base.toolbar.setupShort")}
          text="wide"
          shortcut="Ctrl+E"
          onclick={() => (setupOpen = true)}
        />
      {/if}

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label={t("base.toolbar.settings")} title={t("base.toolbar.settingsTitle")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
    <div class="tabs" role="tablist" aria-label={t("base.tab.label")}>
      <button
        role="tab"
        id="tab-games"
        aria-controls="panel-games"
        aria-selected={gamesTab}
        tabindex={gamesTab ? 0 : -1}
        class:active={gamesTab}
        onclick={() => showTab("games")}
        onkeydown={tabKey}
        title={t("base.tab.gamesTitle")}
      >
        {t("base.tab.games")}{#if info}<span class="tab-count tabular">{fmt(info.games)}</span>{/if}
      </button>
      <button
        role="tab"
        id="tab-players"
        aria-controls="panel-players"
        aria-selected={playersTab}
        tabindex={playersTab ? 0 : -1}
        class:active={playersTab}
        onclick={() => showTab("players")}
        onkeydown={tabKey}
        title={t("base.tab.playersTitle")}
      >
        {t("base.tab.players")}{#if info}<span class="tab-count tabular">{fmt(info.players)}</span>{/if}
      </button>
      <button
        role="tab"
        id="tab-tournaments"
        aria-controls="panel-tournaments"
        aria-selected={tournamentsTab}
        tabindex={tournamentsTab ? 0 : -1}
        class:active={tournamentsTab}
        onclick={() => showTab("tournaments")}
        onkeydown={tabKey}
        title={t("base.tab.tournamentsTitle")}
      >
        {t("base.tab.tournaments")}
      </button>
    </div>
  </header>

  {#if info?.notice}
    <p class="window-notice" role="status">{info.notice}</p>
  {/if}
  {#if indexError}
    <p class="window-notice" role="alert">{indexError}</p>
  {/if}
  {#if isClipboard}
    <div class="clipboard-bar" role="status">
      <span>
        {#each tParts("base.clipboard.text") as part, i (i)}{#if typeof part === "string"}{part}{:else}<strong>{t("base.clipboard.name")}</strong>{/if}{/each}
      </span>
      <span class="push actions">
        <button class="tool labelled" onclick={saveClipboardAs} disabled={busy || !info?.games} title={t("base.clipboard.saveAsTitle")}>
          {t("base.clipboard.saveAs")}
        </button>
      </span>
    </div>
  {/if}
  {#if filtered && gamesTab}
    <div class="search-bar" role="status" aria-live="polite">
      <span class="criteria" title={summary.join(" · ")}>
        {#each summary as part, i (i)}<span class="chip">{part}</span>{/each}
      </span>
      {#if total !== null}
        <span class="tabular count">{t("common.games", { count: total })}</span>
      {/if}
      {#if score && total}
        <span class="score tabular" title={t("base.status.resultsTitle")}>
          <span class="bar" aria-hidden="true">
            <span class="w" style:width="{share(score.whiteWins, score)}%"></span><span class="d" style:width="{share(score.draws, score)}%"></span><span class="b" style:width="{share(score.blackWins, score)}%"></span>
          </span>
          1-0 {share(score.whiteWins, score)} % · ½-½ {share(score.draws, score)} % · 0-1 {share(score.blackWins, score)} %
          <span class="muted">{t("base.status.whites", { percent: whiteScore(score) })}</span>
        </span>
      {/if}
      <span class="push actions">
        <button class="tool labelled" onclick={() => (searchOpen = true)} title={t("base.search.editTitle")}>{t("base.search.edit")}</button>
        <button class="tool labelled" onclick={clearFilters} title={t("base.search.clearTitle")}>{t("base.search.clear")}</button>
      </span>
    </div>
  {/if}

  <main class="window-body" bind:clientWidth={bodyW}>
    <div class="list" id="panel-games" role="tabpanel" aria-labelledby="tab-games" hidden={!gamesTab}>
      {#if base}
        <GameList
          bind:this={list}
          {base}
          bind:query
          bind:total
          bind:score
          rowHeight={rowHeight(settings.listDensity)}
          onselect={onSelect("games")}
          bind:selectedCount
          ondelete={(sel, deleted) => void setDeleted(sel, deleted)}
          onopen={(id) => openGame(id)}
          onmenu={(x, y, target) => (gameMenu = { x, y, target })}
        />
      {:else if infoError}
        <p class="error">{infoError}</p>
      {/if}
    </div>
    {#if playersVisited && base}
      <div class="players-tab" id="panel-players" role="tabpanel" aria-labelledby="tab-players" hidden={!playersTab} bind:clientWidth={tabW}>
        <div class="player-list" style:width="{playersW}px">
          <PlayerList
            bind:this={playerList}
            {base}
            rowHeight={rowHeight(settings.listDensity)}
            onselect={onSelectPlayer}
            onopen={() => playerPanel?.focusGames()}
            onmenu={(x, y, row) => (playerMenu = { x, y, row })}
          />
        </div>
        <Splitter
          orientation="vertical"
          bind:size={layout.value.playersWidth}
          min={260}
          max={playersMax}
          defaultSize={defaults.playersWidth}
          label={t("base.splitter.players")}
        />
        <div class="player-detail">
          <PlayerPanel
            bind:this={playerPanel}
            {base}
            {player}
            bind:eventsHeight={layout.value.eventsHeight}
            defaultEventsHeight={defaults.eventsHeight}
            rowHeight={rowHeight(settings.listDensity)}
            onselect={onSelect("players")}
            onopen={openGame}
            onmenu={(x, y, target) => (gameMenu = { x, y, target })}
          />
        </div>
      </div>
    {/if}
    {#if tournamentsVisited && base}
      <div
        class="players-tab"
        id="panel-tournaments"
        role="tabpanel"
        aria-labelledby="tab-tournaments"
        hidden={!tournamentsTab}
        bind:clientWidth={tournamentsTabW}
      >
        <div class="player-list" style:width="{tournamentsW}px">
          <TournamentList
            bind:this={tournamentList}
            {base}
            rowHeight={rowHeight(settings.listDensity)}
            onselect={onSelectTournament}
            onopen={() => tournamentGames?.focus()}
            onmenu={(x, y, row) => (tournamentMenu = { x, y, row })}
          />
        </div>
        <Splitter
          orientation="vertical"
          bind:size={layout.value.tournamentsWidth}
          min={320}
          max={tournamentsMax}
          defaultSize={defaults.tournamentsWidth}
          label={t("base.splitter.tournaments")}
        />
        <div class="player-detail tournament-detail">
          {#if tournament}
            {@const tour = tournament}
            <header class="tournament-head">
              <div class="tournament-title">
                <strong>{tour.name}</strong>{#if tournamentLabel(tour) !== tour.name}<span class="year">{tour.year}</span>{/if}
              </div>
              <div class="tournament-facts">
                {#if tour.site}<span>{tour.site}</span>{/if}
                {#if tournamentDates(tour)}<span class="tabular">{tournamentDates(tour)}</span>{/if}
                <span class="tabular">{t("common.games", { count: tour.games })}</span>
                {#if tour.averageElo}<span class="tabular">{t("base.tournament.averageElo", { elo: String(tour.averageElo) })}</span>{/if}
              </div>
              <button
                class="tool labelled push"
                onclick={() => void sendToClipboard({ kind: "tournament", key: tour.key })}
                disabled={busy}
                title={t("base.clipboard.sendTitle")}
              >
                {t("base.clipboard.name")}
              </button>
            </header>
            <div class="tournament-games">
              <GameList
                bind:this={tournamentGames}
                {base}
                bind:query={tournamentQuery}
                rowHeight={rowHeight(settings.listDensity)}
                onselect={onSelect("tournaments")}
                onopen={openGame}
                onmenu={(x, y, target) => (gameMenu = { x, y, target })}
              />
            </div>
          {:else}
            <p class="empty-detail">{t("base.empty.chooseTournament")}</p>
          {/if}
        </div>
      </div>
    {/if}
    {#if layout.value.showPreview}
      <Splitter
        orientation="vertical"
        bind:size={layout.value.previewWidth}
        min={240}
        max={previewMax}
        defaultSize={defaults.previewWidth}
        after
        label={t("base.splitter.preview")}
      />
      <aside class="side" style:width="{previewW}px">
        <PreviewPanel
          game={preview}
          message={previewMessage}
          onopen={() => selection && openGame(selection.id)}
          bind:position={previewPosition}
        />
      </aside>
    {/if}
  </main>

  <footer class="statusbar" aria-label={t("base.status.bar")}>
    <span class="cell" title={info?.path ?? ""}>
      {#if infoError}<span class="error">{infoError}</span>{:else if info}{info.name}{/if}
    </span>
    {#if playersTab}
      <span class="cell tabular">{#if info}{t("base.status.players", { count: fmt(info.players) })}{/if}</span>
      <span class="cell">{#if player}{player.name}{/if}</span>
    {:else if tournamentsTab}
      <span class="cell">{#if tournament}{tournamentLabel(tournament)}{/if}</span>
    {:else}
      <span class="cell tabular" aria-live="polite">
        {#if info && total !== null}
          {#if filtered}{t("base.status.filtered", { total, count: info.games })}{:else}{t("base.status.games", { count: info.games })}{/if}
        {/if}
      </span>
      <span class="cell tabular">
        {#if selectedCount > 1}{t("base.status.selected", { count: selectedCount })}{:else if selection && total}{t("base.status.position", { index: fmt(selection.index + 1), total: fmt(total) })}{/if}
      </span>
    {/if}
    <span class="cell grow"></span>
    <span class="cell" class:busy={aiRunning} aria-live="polite">
      {#if reviewStatus}<span class="spinner" aria-hidden="true"></span>{reviewStatus}
        <button class="stop-review" onclick={() => void stopReview()} title={t("base.review.stopTitle")}>{t("base.review.stop")}</button
        >{:else if maintenanceStatus}<span class="spinner" aria-hidden="true"></span>{maintenanceStatus}{:else if task}<span class="spinner" aria-hidden="true"></span>{task}{:else if onlineTask}<button class="status-link" onclick={() => onlineImporter.reopen()}><span class="spinner" aria-hidden="true"></span>{onlineTask}</button>{:else if flash}{flash}{:else if indexStatus}<span class="spinner" aria-hidden="true"></span>{indexStatus}{:else if !inTauri}<span class="muted">{t("base.status.preview")}</span>{:else}<span class="muted">{t("base.status.ready")}</span>{/if}
    </span>
  </footer>
</div>

<ImportDialog bind:this={importer} bind:status={task} onimported={() => (loadInfo(), list?.refresh(), playerList?.refresh(), playerPanel?.refresh())} />
<OnlineImportDialog bind:this={onlineImporter} bind:status={onlineTask} onimported={() => (loadInfo(), list?.refresh(), playerList?.refresh(), playerPanel?.refresh())} />
<SettingsDialog bind:open={settingsOpen} />
<MaintenanceDialog
  bind:open={maintenanceOpen}
  {base}
  name={info?.name}
  games={info?.games ?? 0}
  onchanged={() => {
    loadInfo();
    previewVersion++;
    list?.refresh();
    if (query.position) query = { ...query, position: null };
  }}
/>
<DuplicatesDialog
  bind:open={duplicatesOpen}
  {base}
  name={info?.name}
  onchanged={() => {
    previewVersion++;
    list?.refresh();
    playerList?.refresh();
    playerPanel?.refresh();
  }}
/>
<SearchDialog
  bind:open={searchOpen}
  {base}
  {query}
  {positionLabel}
  previewPosition={layout.value.showPreview ? previewPosition : null}
  onsearch={applySearch}
/>
<SetupDialog
  bind:open={setupOpen}
  initial={previewPosition?.fen}
  title={t("base.setup.title")}
  applyLabel={t("common.search")}
  onapply={(fen) => searchPosition(fen, t("base.search.typedPosition"))}
/>

<Dialog title={alertTitle} bind:open={alertOpen} width="30rem">
  <p>{alertText}</p>
</Dialog>

<Dialog title={t("dialogs.print.title")} bind:open={printOpen} width="30rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <form id="print-form" class="print-form" onsubmit={doPrint}>
    <label>
      {t("dialogs.print.docTitle")}
      <input type="text" bind:value={printTitle} spellcheck="false" maxlength="200" />
    </label>
    <label>
      {t("dialogs.print.docSubtitle")}
      <input type="text" bind:value={printSubtitle} spellcheck="false" maxlength="200" />
    </label>
    {#if printError}<p class="print-error" role="alert">{printError}</p>{/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="print-form">{t("dialogs.print.go")}</Button>
  {/snippet}
</Dialog>

<ReviewDialog
  bind:open={reviewOpen}
  mode="base"
  {engines}
  estimate={reviewEstimate}
  what={reviewWhat}
  aiEstimate={(level, redo) => (base ? aiEstimateBase(base, reviewSel, level, redo) : Promise.reject(new Error("base")))}
  onstart={(s, workers, redo, ai, aiRedo) => void startReview(s, workers, redo, ai, aiRedo)}
  onmanage={() => {
    reviewOpen = false;
    enginesOpen = true;
  }}
/>
<EnginesDialog bind:open={enginesOpen} selected={settings.engine} onsaved={(list) => (engines = list)} />

<Dialog title={t("base.dialog.reviewRunning")} bind:open={stopAskOpen} width="28rem" closeLabel={t("base.dialog.continueReview")} closeVariant="secondary">
  <p>{t("base.dialog.stopText")}</p>
  {#snippet actions()}
    <Button variant="primary" onclick={() => void stopAndClose()}>{t("base.dialog.stopAndClose")}</Button>
  {/snippet}
</Dialog>

{#if tournamentMenu}
  <ContextMenu
    x={tournamentMenu.x}
    y={tournamentMenu.y}
    entries={tournamentMenuEntries(tournamentMenu.row)}
    label={t("base.tab.tournaments")}
    onclose={() => (tournamentMenu = null)}
  />
{/if}
{#if playerMenu}
  <ContextMenu
    x={playerMenu.x}
    y={playerMenu.y}
    entries={playerMenuEntries(playerMenu.row)}
    label={t("base.tab.players")}
    onclose={() => (playerMenu = null)}
  />
{/if}
{#if gameMenu}
  <ContextMenu x={gameMenu.x} y={gameMenu.y} entries={gameMenuEntries} label={t("base.tab.games")} onclose={() => (gameMenu = null)} />
{/if}
{#if base}
  <CopyToBaseDialog
    bind:open={copyToOpen}
    source={base}
    selection={copyToSel}
    what={copyToWhat}
    ondone={(r, name) => say(t("base.flash.copiedTo", { count: r.games, name }))}
  />
{/if}

<Dialog title={t("base.menu.help.shortcuts")} bind:open={helpOpen} width="34rem">
  <dl class="shortcuts">
    <dt><kbd>↑</kbd> <kbd>↓</kbd> <kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>{t("base.help.navigate")}</dd>
    <dt><kbd>{t("base.key.home")}</kbd> <kbd>{t("base.key.end")}</kbd></dt><dd>{t("base.help.firstLast")}</dd>
    <dt><kbd>{t("base.key.enter")}</kbd> · {t("base.key.doubleClick")}</dt><dd>{t("base.help.open")}</dd>
    <dt><kbd>{t("base.key.shift")}</kbd>+{t("base.key.click")} ·<kbd>{t("base.key.shift")}</kbd>+<kbd>↑</kbd> <kbd>↓</kbd></dt><dd>{t("base.help.rangeSelect")}</dd>
    <dt><kbd>Ctrl</kbd>+{t("base.key.click")}</dt><dd>{t("base.help.ctrlClick")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>A</kbd></dt><dd>{t("base.help.selectAll")}</dd>
    <dt><kbd>{t("base.key.delete")}</kbd></dt><dd>{t("base.help.delete")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>C</kbd></dt><dd>{t("base.help.copy")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>V</kbd></dt><dd>{t("base.help.paste")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>1</kbd> · <kbd>Ctrl</kbd>+<kbd>2</kbd></dt><dd>{t("base.help.tabs")}</dd>
    <dt>{t("base.help.playersTab")}</dt><dd>{#each tParts("base.help.playerEnter") as part, i (i)}{#if typeof part === "string"}{part}{:else}<kbd>{t("base.key.enter")}</kbd>{/if}{/each}</dd>
    <dt>{t("base.key.wheel")}</dt><dd>{t("base.help.wheel")}</dd>
    <dt><kbd>F3</kbd></dt><dd>{t("base.help.search")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>F</kbd></dt><dd>{#each tParts("base.help.searchPlayer") as part, i (i)}{#if typeof part === "string"}{part}{:else}<kbd>{t("base.key.escape")}</kbd>{/if}{/each}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>{t("base.key.shift")}</kbd>+<kbd>F</kbd></dt><dd>{t("base.help.searchPosition")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>E</kbd></dt><dd>{t("base.help.setup")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>I</kbd></dt><dd>{t("base.help.import")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>{t("base.help.newGame")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>W</kbd></dt><dd>{t("base.help.closeWindow")}</dd>
    <dt><kbd>F10</kbd> · <kbd>Alt</kbd>+{t("base.key.letter")}</dt><dd>{t("base.help.menus")}</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Tab</kbd> · <kbd>Ctrl</kbd>+<kbd>{t("base.key.shift")}</kbd>+<kbd>Tab</kbd></dt><dd>{t("base.help.windows")}</dd>
  </dl>
</Dialog>

<style>
  .print-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .print-form label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .print-form input {
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  .print-error {
    margin: 0;
    color: var(--danger);
    font-size: var(--text-sm);
  }
  .list {
    flex: 1;
    min-width: 0;
    overflow-x: auto;
  }
  .list[hidden],
  .players-tab[hidden] {
    display: none;
  }
  .players-tab {
    flex: 1;
    display: flex;
    min-width: 0;
  }
  .player-list {
    flex: none;
    min-width: 0;
    border-right: 1px solid var(--border);
  }
  .player-detail {
    flex: 1;
    min-width: 0;
  }
  .tournament-detail {
    display: flex;
    flex-direction: column;
  }
  .tournament-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border);
  }
  .tournament-title {
    font-size: var(--text-md);
  }
  .tournament-title .year {
    margin-left: var(--space-1-5);
    color: var(--text-secondary);
  }
  .tournament-facts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }
  .tournament-games {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
  }
  .empty-detail {
    margin: var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .clipboard-bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 34px;
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--border);
    background: var(--accent-subtle);
    font-size: var(--text-sm);
  }
  .side {
    flex: none;
    min-width: 0;
    border-left: 1px solid var(--border);
  }
  .error {
    padding: var(--space-6);
    color: var(--danger);
  }

  .search-bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-3);
    border-bottom: 1px solid var(--border);
    background: var(--accent-subtle);
    font-size: var(--text-sm);
  }
  .criteria {
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-1);
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .chip {
    flex: none;
    padding: 1px var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .count {
    flex: none;
    font-weight: var(--weight-medium);
  }
  .search-bar .actions {
    display: flex;
    flex: none;
    gap: var(--space-1);
    margin-left: auto;
  }
  .score {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    white-space: nowrap;
  }
  /* Barre des résultats : Blancs gagnent, nulles, Noirs gagnent. */
  .bar {
    display: inline-flex;
    width: 90px;
    height: 10px;
    overflow: hidden;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
  }
  .bar .w {
    background: #f4f1ea;
  }
  .bar .d {
    background: #9a9a9a;
  }
  .bar .b {
    background: #2b2b2b;
  }
  .outcome {
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }
  .outcome:disabled {
    color: var(--text-disabled);
    border-color: var(--border);
  }
  .tabs {
    display: flex;
    gap: var(--space-0-5);
    padding: var(--space-1) var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    height: 28px;
    margin-bottom: -1px;
    padding: 0 var(--space-3);
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: none;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }
  .tabs button.active {
    border-color: var(--border);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  .tabs button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .tab-count {
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
  }
  .stop-review {
    height: 18px;
    margin-left: var(--space-2);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .stop-review:hover {
    background: var(--bg-hover);
  }
</style>
