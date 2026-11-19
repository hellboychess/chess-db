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
  import type { BaseReviewEvent, EngineConfig, ReviewEstimate, ReviewSettings } from "$lib/chess/types";
  import {
    baseReviewEstimate,
    listEngines,
    onBaseReview,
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
  } from "$lib/api";
  import { persistedLayout } from "$lib/layout.svelte";
  import { rowHeight, settings } from "$lib/settings.svelte";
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

  const fmt = (n: number) => n.toLocaleString("fr-FR");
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
      setWindowTitle(`${info.name} — ${fmt(info.games)} partie${info.games > 1 ? "s" : ""}`);
    } catch (e) {
      infoError = String(e);
    }
  }

  onMount(() => {
    windowParams<{ base: string | null }>().then((p) => {
      if (!p?.base) {
        infoError = "Aucune base indiquée pour cette fenêtre.";
        return;
      }
      base = p.base;
      loadInfo().then(() => {
        // Index absent ou périmé : construction en arrière-plan (rattrapage), sauf si
        // l'utilisateur l'a désactivée dans les Paramètres.
        if (settings.autoIndex && info && info.games > 0 && !info.positionIndex) ensureIndex();
        const req = takePositionSearch(base);
        if (req) searchPosition(req.fen, req.label);
      });
    });
    const stopRequests = onPositionSearch(
      () => base,
      (req) => searchPosition(req.fen, req.label),
    );
    const stopProgress = onIndexProgress((p) => {
      if (p.base !== base) return;
      indexStatus = p.finished ? "" : `Index des positions : ${Math.floor((p.done * 100) / Math.max(1, p.total))} %`;
    });
    const stopMaintenance = onMaintenanceProgress((p) => {
      if (p.key !== base) return;
      const label = MAINTENANCE_STEPS[p.step] ?? "Entretien de la base";
      maintenanceStatus = p.finished ? "" : `${label} : ${Math.floor((p.done * 100) / Math.max(1, p.total))} %`;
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
      stopRequests();
    };
  });

  const clearFilters = () => (query = withoutFilters(query));

  // --- Recherche multi-critères ---
  let searchOpen = $state(false);
  const OUTCOME_LABELS = { win: "victoires", loss: "défaites", draw: "nulles" } as const;
  /** Résumé des filtres actifs (barre de recherche). */
  const summary = $derived.by(() => {
    const parts: string[] = [];
    const p = query.player?.trim();
    if (p) parts.push(`Joueur : ${p}${query.outcome ? ` (${OUTCOME_LABELS[query.outcome]})` : ""}`);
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
  const MAINTENANCE_STEPS: Record<string, string> = {
    backup: "Copie de sauvegarde",
    copy: "Compactage, recopie des parties",
    index: "Compactage, index des positions",
    restore: "Restauration",
  };

  /** Fichier › Copie de sauvegarde : un fichier daté, dans le dossier Sauvegardes par défaut. */
  async function backupNow() {
    if (!base || busy) return;
    const path = await pickBackupSaveFile(await suggestedBackupPath(info?.name ?? "Base"));
    if (!path) return;
    task = "Copie de sauvegarde…";
    try {
      await backupBase(base, path);
      say(`Copie de sauvegarde enregistrée : ${path.split(/[\\/]/).pop()}`);
    } catch (e) {
      alert("Copie de sauvegarde impossible", e);
    } finally {
      task = "";
    }
  }

  /** Construit l'index des positions s'il manque (la liste reste consultable pendant ce temps). */
  function ensureIndex(): Promise<void> {
    indexing ??= (async () => {
      indexError = "";
      if (!indexStatus) indexStatus = "Index des positions : 0 %";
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
    task = "Envoi dans le presse-papiers…";
    try {
      const r = await fillClipboardBase(base, source);
      task = "";
      if (r.path !== base) say(`${plural(r.games, "partie")} envoyée${r.games > 1 ? "s" : ""} dans le presse-papiers`);
      await openBaseWindow(r.path);
    } catch (e) {
      alert("Envoi dans le presse-papiers impossible", e);
    } finally {
      task = "";
    }
  }
  /** Presse-papiers : toutes ses parties copiées dans une base choisie ou nouvelle. */
  function saveClipboardAs() {
    copyToSel = { query: { hideDeleted: true }, ranges: null };
    copyToWhat = info ? `les ${plural(info.games, "partie")} du presse-papiers` : "les parties du presse-papiers";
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
      if (n > 1) say(`${fmt(n)} parties ${deleted ? "supprimées" : "rétablies"}`);
    } catch (e) {
      alert("Suppression impossible", e);
    }
  }
  const plural = (n: number, word: string) => `${fmt(n)} ${word}${n > 1 ? "s" : ""}`;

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
    task = n > 1 ? `Copie de ${plural(n, "partie")}…` : "Copie…";
    try {
      const r = await copyGames(base, sel);
      say(
        r.pgn
          ? `${r.games > 1 ? `${plural(r.games, "partie")} copiées` : "Partie copiée"} (PGN)`
          : `${plural(r.games, "partie")} copiées : à coller dans une base (trop pour le PGN du presse-papiers)`,
      );
    } catch (e) {
      alert("Copie impossible", e);
    } finally {
      task = "";
    }
  }

  /** Ctrl+V : les parties du presse-papiers, ajoutées à la fin de la base. */
  async function paste() {
    if (!base || busy) return;
    task = "Collage…";
    try {
      const r = await pasteGames(
        base,
        (p) => {
          if (p.finished) {
            task = "";
            say(`${p.done > 1 ? `${plural(p.done, "partie")} collées` : "Partie collée"} à la fin de la base`);
          } else if (p.total > 2000) task = `Collage : ${pct(p)} %`;
        },
        settings.autoIndex,
      );
      // La liste est aussi relue à l'évènement « base changée » (autres fenêtres).
      loadInfo();
      list?.refresh();
      if (r.gamesWithErrors > 0)
        alert(
          "Parties collées",
          `${plural(r.games, "partie")} collée${r.games > 1 ? "s" : ""}, dont ${plural(r.gamesWithErrors, "partie")} tronquée${r.gamesWithErrors > 1 ? "s" : ""} sur un coup illégal (marquées d'un « ! » dans la liste).`,
        );
    } catch (e) {
      alert("Collage impossible", e);
    } finally {
      task = "";
    }
  }

  const fileName = (s: string) => `${s.replace(/[\\/:*?"<>|]+/g, " ").trim() || "parties"}.pgn`;

  /** Exporte en PGN la sélection, la liste affichée (`all`) ou toute la base (`base`). */
  async function exportPgn(what: "selection" | "list" | "base") {
    if (!base || busy) return;
    const sel = what === "selection" ? activeSelection() : what === "list" ? list?.getAll() : null;
    if (what !== "base" && !sel) return;
    const name = info?.name ?? "parties";
    const suggested = what === "base" ? name : what === "list" ? `${name} - recherche` : `${name} - sélection`;
    const path = await pickSaveFile(
      what === "base" ? "Exporter toute la base en PGN" : what === "list" ? "Exporter la liste en PGN" : "Exporter la sélection en PGN",
      fileName(suggested),
    );
    if (!path) return;
    task = "Export…";
    try {
      const r = await exportGames(base, sel ?? null, path, (p) => {
        if (!p.finished) task = `Export : ${pct(p)} %`;
      });
      const file = path.split(/[\\/]/).pop();
      say(`${r.games > 1 ? `${plural(r.games, "partie")} exportées` : "Partie exportée"} dans ${file}`);
    } catch (e) {
      alert("Export impossible", e);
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
      ? `Impossible de lire la partie : ${previewError}`
      : playersTab || tournamentsTab
        ? !(playersTab ? player : tournament)
          ? playersTab
            ? "Choisissez un joueur."
            : "Choisissez un tournoi."
          : !preview
            ? "Chargement…"
            : ""
        : total === 0
          ? filtered
            ? "Aucune partie ne correspond aux filtres."
            : "La base est vide."
          : !preview
            ? "Chargement…"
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
  const reviewRunning = $derived(reviewStarted && !baseReview?.finished);
  let stopAskOpen = $state(false);

  /** `sel` : parties choisies ; `null` : toute la base. */
  async function openReview(sel: GameSelection | null) {
    if (!base || reviewRunning) return;
    const n = sel ? countOf(sel) : (info?.games ?? 0);
    if (sel && n === 0) return;
    reviewSel = sel;
    reviewWhat = !sel ? "toute la base" : n > 1 ? `les ${plural(n, "partie")} sélectionnées` : "la partie sélectionnée";
    reviewEstimate = null;
    reviewOpen = true;
    listEngines()
      .then((l) => (engines = l))
      .catch(() => {});
    try {
      reviewEstimate = await baseReviewEstimate(base, sel);
    } catch (e) {
      reviewOpen = false;
      alert("Analyse impossible", e);
    }
  }

  async function startReview(s: ReviewSettings, workers: number, redo: boolean) {
    if (!base) return;
    baseReview = null;
    reviewStarted = true;
    try {
      await startBaseReview(base, reviewSel, s, workers, redo);
    } catch (e) {
      reviewStarted = false;
      alert("Analyse impossible", e);
    }
  }

  onMount(() => {
    const stop = onBaseReview((ev) => {
      baseReview = ev;
      if (!ev.finished) return;
      reviewStarted = false;
      list?.refresh();
      previewVersion++;
      const done = ev.done > 1 ? `${plural(ev.done, "partie")} analysées et annotées` : ev.done ? "1 partie analysée et annotée" : "aucune partie analysée";
      const failed = ev.failed ? ` (${plural(ev.failed, "partie")} non analysée${ev.failed > 1 ? "s" : ""})` : "";
      if (ev.error && !ev.cancelled) alert("Analyse interrompue", `${ev.error}\n${done}${failed}.`);
      else if (ev.error && ev.failed) alert("Analyse des parties", `${done}${failed} : ${ev.error}`);
      say(`${ev.cancelled ? "Analyse arrêtée : " : "Analyse terminée : "}${done}${failed}`);
    });
    return () => void stop.then((f) => f());
  });

  const reviewStatus = $derived.by(() => {
    const ev = baseReview;
    if (!reviewRunning) return "";
    if (!ev) return "Analyse : lancement des moteurs…";
    const left = ev.pliesDone > 0 ? (ev.elapsedMs / ev.pliesDone) * (ev.plies - ev.pliesDone) : 0;
    return `Analyse : ${fmt(ev.done)} / ${plural(ev.total, "partie")}${left > 0 ? ` · reste environ ${formatDuration(left)}` : ""}`;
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
    copyToWhat = n > 1 ? `les ${plural(n, "partie")} sélectionnées` : "la partie sélectionnée";
    copyToOpen = true;
  }
  const gameMenuEntries = $derived.by((): MenuItem[] => {
    const n = gameMenu ? countOf(activeSelection()) : 0;
    const several = n > 1;
    const header = gamesTab ? selectedHeader : null;
    // Clic droit sur un nom : ses parties (joueur, avec les deux couleurs) ou celles du
    // tournoi, envoyées dans le presse-papiers. Touche Menu : les trois.
    const t = gameMenu?.target;
    const known = (s: string) => !!s && s !== "?";
    const clip: MenuItem[] = [];
    if (t && known(t.header.event) && (t.column === "event" || t.column === null)) {
      clip.push({
        label: `Tournoi « ${t.header.event} » dans le presse-papiers`,
        run: () => void sendToClipboard({ kind: "tournamentOf", game: t.header.id }),
        disabled: busy,
      });
    }
    for (const white of [true, false]) {
      const name = white ? t?.header.white : t?.header.black;
      if (t && name && known(name) && (t.column === (white ? "white" : "black") || t.column === null)) {
        clip.push({
          label: `Parties de « ${name} » dans le presse-papiers`,
          run: () => void sendToClipboard({ kind: "playerOf", game: t.header.id, white }),
          disabled: busy,
        });
      }
    }
    return [
      ...(clip.length ? ([...clip, "separator"] as MenuItem[]) : []),
      { label: "Ouvrir la partie", shortcut: "Entrée", run: () => selection && openGame(selection.id), disabled: !selection },
      "separator",
      { label: several ? `Copier les ${fmt(n)} parties` : "Copier la partie", shortcut: gamesTab ? "Ctrl+C" : undefined, run: () => void copySelection(), disabled: busy || n === 0 },
      ...(!gamesTab ? [] : [{ label: "Coller des parties", shortcut: "Ctrl+V", run: () => void paste(), disabled: busy || !base }]),
      { label: several ? `Copier les ${fmt(n)} parties vers une base…` : "Copier la partie vers une base…", run: openCopyTo, disabled: busy || n === 0 },
      { label: several ? `Exporter les ${fmt(n)} parties en PGN…` : "Exporter la partie en PGN…", run: () => void exportPgn("selection"), disabled: busy || n === 0 },
      {
        label: several ? `Analyser les ${fmt(n)} parties…` : "Analyser la partie…",
        run: () => void openReview(activeSelection()),
        disabled: reviewRunning || n === 0,
      },
      ...(header
        ? ([
            "separator",
            {
              label: `${header.deleted ? "Rétablir" : "Supprimer"} ${several ? `les ${fmt(n)} parties` : "la partie"}`,
              shortcut: "Suppr",
              run: () => list?.deleteSelection(),
              disabled: busy,
            },
          ] as MenuItem[])
        : []),
    ];
  });

  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Accueil", run: showHome },
        { label: "Importer un PGN dans cette base…", shortcut: "Ctrl+I", run: () => importer.start(base, info?.name), disabled: !!task || !base },
        "separator",
        {
          label: selectedCount > 1 ? `Exporter les ${fmt(selectedCount)} parties sélectionnées en PGN…` : "Exporter la partie sélectionnée en PGN…",
          run: () => void exportPgn("selection"),
          disabled: busy || !base || !gamesTab || selectedCount === 0,
        },
        { label: "Exporter la liste trouvée en PGN…", run: () => void exportPgn("list"), disabled: busy || !base || !gamesTab || !filtered || !total },
        { label: "Exporter toute la base en PGN…", run: () => void exportPgn("base"), disabled: busy || !base || !info?.games },
        "separator",
        { label: "Copie de sauvegarde de la base…", run: () => void backupNow(), disabled: busy || !base },
        { label: "Maintenance (vérifier, compacter, restaurer)…", run: () => (maintenanceOpen = true), disabled: !base },
        { label: "Rechercher les doublons…", run: () => (duplicatesOpen = true), disabled: busy || !base || !info?.games },
        "separator",
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
        "separator",
        { label: "Fermer la fenêtre", shortcut: "Ctrl+W", run: closeWindow },
      ],
    },
    {
      label: "Édition",
      items: [
        {
          label: selectedCount > 1 ? `Copier les ${fmt(selectedCount)} parties` : "Copier la partie",
          shortcut: "Ctrl+C",
          run: () => void copySelection(),
          disabled: busy || !gamesTab || selectedCount === 0,
        },
        { label: "Coller des parties", shortcut: "Ctrl+V", run: () => void paste(), disabled: busy || !base },
        { label: "Tout sélectionner", shortcut: "Ctrl+A", run: () => list?.selectAll(), disabled: !gamesTab || !total },
        "separator",
        { label: "Rechercher des parties…", shortcut: "F3", run: () => (searchOpen = true), disabled: !base },
        { label: "Rechercher un joueur", shortcut: "Ctrl+F", run: focusSearch },
        "separator",
        {
          label: "Rechercher la position de l'aperçu",
          shortcut: "Ctrl+Maj+F",
          run: searchPreview,
          disabled: !previewPosition || !layout.value.showPreview,
        },
        { label: "Saisir une position à rechercher…", shortcut: "Ctrl+E", run: () => (setupOpen = true) },
        { label: "Retirer la recherche de position", run: clearPosition, disabled: !query.position },
        "separator",
        { label: "Effacer les filtres", run: clearFilters, disabled: !filtered || !gamesTab },
      ],
    },
    {
      label: "Partie",
      items: [
        { label: "Ouvrir la partie", shortcut: "Entrée", run: () => selection && openGame(selection.id), disabled: !selection },
        { label: "Nouvelle partie", shortcut: "Ctrl+N", run: () => openGameWindow({}) },
        "separator",
        {
          label: selectedCount > 1
            ? `${selectedHeader?.deleted ? "Rétablir" : "Supprimer"} les ${fmt(selectedCount)} parties`
            : selectedHeader?.deleted
              ? "Rétablir la partie"
              : "Supprimer la partie",
          shortcut: "Suppr",
          run: () => list?.deleteSelection(),
          disabled: !selectedHeader || !gamesTab,
        },
      ],
    },
    {
      label: "Moteurs",
      items: [
        {
          label: selectedCount > 1 ? `Analyser les ${fmt(selectedCount)} parties sélectionnées…` : "Analyser la partie sélectionnée…",
          run: () => void openReview(activeSelection()),
          disabled: reviewRunning || !base || selectedCount === 0,
        },
        { label: "Analyser toute la base…", run: () => void openReview(null), disabled: reviewRunning || !base || !info?.games },
        { label: "Arrêter l'analyse", run: () => void stopReview(), disabled: !reviewRunning },
        "separator",
        { label: "Gérer les moteurs…", run: () => (enginesOpen = true) },
      ],
    },
    {
      label: "Affichage",
      items: [
        { label: "Parties", shortcut: "Ctrl+1", run: () => showTab("games"), checked: gamesTab },
        { label: "Joueurs", shortcut: "Ctrl+2", run: () => showTab("players"), checked: playersTab },
        { label: "Tournois", shortcut: "Ctrl+3", run: () => showTab("tournaments"), checked: tournamentsTab },
        "separator",
        { label: "Aperçu de la partie", run: () => (layout.value.showPreview = !layout.value.showPreview), checked: layout.value.showPreview },
        { label: "Masquer les parties supprimées", run: () => (settings.hideDeleted = !settings.hideDeleted), checked: settings.hideDeleted },
        {
          label: "Liste aérée",
          run: () => (settings.listDensity = settings.listDensity === "compact" ? "comfortable" : "compact"),
          checked: settings.listDensity === "comfortable",
        },
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        { label: "Réinitialiser la disposition", run: layout.reset },
      ],
    },
    windowMenu(),
    {
      label: "Aide",
      items: [{ label: "Raccourcis clavier", shortcut: "F1", run: () => (helpOpen = true) }],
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
    <div class="toolbar" role="toolbar" aria-label="Outils">
      <ToolButton icon="home" label="Accueil" text="wide" title="Revenir à l'accueil (liste des bases)" onclick={showHome} />
      <ToolButton
        icon="import"
        label="Importer un PGN dans cette base"
        short="Importer"
        text="wide"
        shortcut="Ctrl+I"
        disabled={!!task || !base}
        onclick={() => importer.start(base, info?.name)}
      />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton
        icon="open"
        label="Ouvrir la partie"
        text="wide"
        shortcut="Entrée"
        title="Ouvrir la partie dans une nouvelle fenêtre"
        disabled={!selection}
        onclick={() => selection && openGame(selection.id)}
      />
      <ToolButton icon="newGame" label="Nouvelle partie" shortcut="Ctrl+N" title="Jouer une partie depuis la position initiale" onclick={() => openGameWindow({})} />

      {#if gamesTab}
        <span class="tool-sep" aria-hidden="true"></span>
        <ToolButton
          icon="copy"
          label={selectedCount > 1 ? `Copier les ${fmt(selectedCount)} parties` : "Copier la partie"}
          shortcut="Ctrl+C"
          disabled={busy || selectedCount === 0}
          onclick={() => void copySelection()}
        />
        <ToolButton icon="paste" label="Coller des parties" shortcut="Ctrl+V" disabled={busy || !base} onclick={() => void paste()} />
        <ToolButton icon="copyTo" label="Copier vers une base…" disabled={busy || selectedCount === 0} onclick={openCopyTo} />
        <ToolButton
          icon="export"
          label="Exporter la sélection en PGN…"
          disabled={busy || selectedCount === 0}
          onclick={() => void exportPgn("selection")}
        />
        <ToolButton
          icon="review"
          label={selectedCount > 1 ? `Analyser les ${fmt(selectedCount)} parties…` : "Analyser la partie…"}
          disabled={reviewRunning || !base || selectedCount === 0}
          onclick={() => void openReview(activeSelection())}
        />
        <ToolButton
          icon="trash"
          label={selectedHeader?.deleted ? "Rétablir la sélection" : "Supprimer la sélection"}
          shortcut="Suppr"
          disabled={busy || !selectedHeader}
          onclick={() => list?.deleteSelection()}
        />
        <span class="tool-sep" aria-hidden="true"></span>

        <label class="searchbox">
          <span class="visually-hidden">Rechercher un joueur</span>
          <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
          <input bind:this={search} type="search" placeholder="Joueur, Blancs ou Noirs (Ctrl+F)" bind:value={query.player} spellcheck="false" autocomplete="off" />
        </label>
        <select
          class="outcome"
          bind:value={query.outcome}
          disabled={!query.player?.trim()}
          aria-label="Résultat du joueur cherché"
          title={query.player?.trim() ? "Résultat du joueur cherché" : "Tapez d'abord un nom de joueur"}
        >
          <option value={null}>Toutes les parties</option>
          <option value="win">Victoires uniquement</option>
          <option value="loss">Défaites uniquement</option>
          <option value="draw">Parties nulles</option>
        </select>
        <ToolButton
          icon="filter"
          label="Rechercher…"
          text="wide"
          shortcut="F3"
          title="Recherche multi-critères : joueurs, tournoi, dates, Elo, ECO, position…"
          disabled={!base}
          onclick={() => (searchOpen = true)}
        />
        <ToolButton
          icon="fen"
          label="Position"
          text="wide"
          shortcut="Ctrl+Maj+F"
          title="Parties qui atteignent la position affichée dans l'aperçu, transpositions comprises"
          disabled={!previewPosition || !layout.value.showPreview}
          onclick={searchPreview}
        />
        <ToolButton
          icon="board"
          label="Saisir une position à rechercher"
          short="Saisir…"
          text="wide"
          shortcut="Ctrl+E"
          onclick={() => (setupOpen = true)}
        />
      {/if}

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
    <div class="tabs" role="tablist" aria-label="Contenu de la base">
      <button
        role="tab"
        id="tab-games"
        aria-controls="panel-games"
        aria-selected={gamesTab}
        tabindex={gamesTab ? 0 : -1}
        class:active={gamesTab}
        onclick={() => showTab("games")}
        onkeydown={tabKey}
        title="Liste des parties (Ctrl+1)"
      >
        Parties{#if info}<span class="tab-count tabular">{fmt(info.games)}</span>{/if}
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
        title="Joueurs de la base, leurs tournois et leurs parties (Ctrl+2)"
      >
        Joueurs{#if info}<span class="tab-count tabular">{fmt(info.players)}</span>{/if}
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
        title="Tournois de la base (un tournoi par année) et leurs parties (Ctrl+3)"
      >
        Tournois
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
      <span
        ><strong>Presse-papiers</strong> — base temporaire : son contenu est remplacé au prochain envoi (clic droit sur un
        tournoi ou un joueur).</span
      >
      <span class="push actions">
        <button class="tool labelled" onclick={saveClipboardAs} disabled={busy || !info?.games} title="Copier toutes les parties du presse-papiers dans une base existante ou nouvelle">
          Enregistrer comme base…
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
        <span class="tabular count">{fmt(total)} partie{total > 1 ? "s" : ""}</span>
      {/if}
      {#if score && total}
        <span class="score tabular" title="Résultats des parties trouvées">
          <span class="bar" aria-hidden="true">
            <span class="w" style:width="{share(score.whiteWins, score)}%"></span><span class="d" style:width="{share(score.draws, score)}%"></span><span class="b" style:width="{share(score.blackWins, score)}%"></span>
          </span>
          1-0 {share(score.whiteWins, score)} % · ½-½ {share(score.draws, score)} % · 0-1 {share(score.blackWins, score)} %
          <span class="muted">— Blancs {whiteScore(score)} %</span>
        </span>
      {/if}
      <span class="push actions">
        <button class="tool labelled" onclick={() => (searchOpen = true)} title="Modifier la recherche (F3)">Modifier…</button>
        <button class="tool labelled" onclick={clearFilters} title="Retirer tous les filtres">Tout retirer</button>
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
          />
        </div>
        <Splitter
          orientation="vertical"
          bind:size={layout.value.playersWidth}
          min={260}
          max={playersMax}
          defaultSize={defaults.playersWidth}
          label="Largeur de la liste des joueurs"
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
          label="Largeur de la liste des tournois"
        />
        <div class="player-detail tournament-detail">
          {#if tournament}
            {@const t = tournament}
            <header class="tournament-head">
              <div class="tournament-title">
                <strong>{t.name}</strong>{#if tournamentLabel(t) !== t.name}<span class="year">{t.year}</span>{/if}
              </div>
              <div class="tournament-facts">
                {#if t.site}<span>{t.site}</span>{/if}
                {#if tournamentDates(t)}<span class="tabular">{tournamentDates(t)}</span>{/if}
                <span class="tabular">{plural(t.games, "partie")}</span>
                {#if t.averageElo}<span class="tabular">Elo moyen {t.averageElo}</span>{/if}
              </div>
              <button
                class="tool labelled push"
                onclick={() => void sendToClipboard({ kind: "tournament", key: t.key })}
                disabled={busy}
                title="Envoyer les parties de ce tournoi dans la base temporaire Presse-papiers"
              >
                Presse-papiers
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
            <p class="empty-detail">Choisissez un tournoi dans la liste.</p>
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
        label="Largeur de l'aperçu"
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

  <footer class="statusbar" aria-label="Barre d'état">
    <span class="cell" title={info?.path ?? ""}>
      {#if infoError}<span class="error">{infoError}</span>{:else if info}{info.name}{/if}
    </span>
    {#if playersTab}
      <span class="cell tabular">{#if info}{fmt(info.players)} joueurs{/if}</span>
      <span class="cell">{#if player}{player.name}{/if}</span>
    {:else if tournamentsTab}
      <span class="cell">{#if tournament}{tournamentLabel(tournament)}{/if}</span>
    {:else}
      <span class="cell tabular" aria-live="polite">
        {#if info && total !== null}
          {#if filtered}{fmt(total)} sur {fmt(info.games)} parties (filtre){:else}{fmt(info.games)} parties{/if}
        {/if}
      </span>
      <span class="cell tabular">
        {#if selectedCount > 1}{fmt(selectedCount)} parties sélectionnées{:else if selection && total}Partie {fmt(selection.index + 1)} sur {fmt(total)}{/if}
      </span>
    {/if}
    <span class="cell grow"></span>
    <span class="cell" aria-live="polite">
      {#if reviewStatus}<span class="spinner" aria-hidden="true"></span>{reviewStatus}
        <button class="stop-review" onclick={() => void stopReview()} title="Arrêter l'analyse (les parties déjà faites restent enregistrées)">Arrêter</button
        >{:else if maintenanceStatus}<span class="spinner" aria-hidden="true"></span>{maintenanceStatus}{:else if task}<span class="spinner" aria-hidden="true"></span>{task}{:else if flash}{flash}{:else if indexStatus}<span class="spinner" aria-hidden="true"></span>{indexStatus}{:else if !inTauri}<span class="muted">Aperçu hors de l'app : base fictive</span>{:else}<span class="muted">Prêt</span>{/if}
    </span>
  </footer>
</div>

<ImportDialog bind:this={importer} bind:status={task} onimported={() => (loadInfo(), list?.refresh(), playerList?.refresh(), playerPanel?.refresh())} />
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
  title="Rechercher une position"
  applyLabel="Rechercher"
  onapply={(fen) => searchPosition(fen, "position saisie")}
/>

<Dialog title={alertTitle} bind:open={alertOpen} width="30rem">
  <p>{alertText}</p>
</Dialog>

<ReviewDialog
  bind:open={reviewOpen}
  mode="base"
  {engines}
  estimate={reviewEstimate}
  what={reviewWhat}
  onstart={(s, workers, redo) => void startReview(s, workers, redo)}
  onmanage={() => {
    reviewOpen = false;
    enginesOpen = true;
  }}
/>
<EnginesDialog bind:open={enginesOpen} selected={settings.engine} onsaved={(list) => (engines = list)} />

<Dialog title="Analyse en cours" bind:open={stopAskOpen} width="28rem" closeLabel="Continuer l'analyse" closeVariant="secondary">
  <p>
    L'analyse des parties de cette base est en cours. L'arrêter pour fermer la fenêtre ? Les parties déjà analysées restent
    enregistrées ; une nouvelle analyse reprendra les autres.
  </p>
  {#snippet actions()}
    <Button variant="primary" onclick={() => void stopAndClose()}>Arrêter et fermer</Button>
  {/snippet}
</Dialog>

{#if tournamentMenu}
  {@const row = tournamentMenu.row}
  <ContextMenu
    x={tournamentMenu.x}
    y={tournamentMenu.y}
    entries={[
      {
        label: `Envoyer « ${tournamentLabel(row)} » dans le presse-papiers`,
        run: () => void sendToClipboard({ kind: "tournament", key: row.key }),
        disabled: busy,
      },
    ]}
    label="Tournois"
    onclose={() => (tournamentMenu = null)}
  />
{/if}
{#if gameMenu}
  <ContextMenu x={gameMenu.x} y={gameMenu.y} entries={gameMenuEntries} label="Parties" onclose={() => (gameMenu = null)} />
{/if}
{#if base}
  <CopyToBaseDialog
    bind:open={copyToOpen}
    source={base}
    selection={copyToSel}
    what={copyToWhat}
    ondone={(r, name) => say(`${r.games > 1 ? `${plural(r.games, "partie")} copiées` : "Partie copiée"} à la fin de « ${name} »`)}
  />
{/if}

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="34rem">
  <dl class="shortcuts">
    <dt><kbd>↑</kbd> <kbd>↓</kbd> <kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>Parcourir la liste</dd>
    <dt><kbd>Origine</kbd> <kbd>Fin</kbd></dt><dd>Première, dernière ligne</dd>
    <dt><kbd>Entrée</kbd> · double-clic</dt><dd>Ouvrir la partie dans une nouvelle fenêtre</dd>
    <dt><kbd>Maj</kbd>+clic · <kbd>Maj</kbd>+<kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Sélectionner une suite de parties</dd>
    <dt><kbd>Ctrl</kbd>+clic</dt><dd>Ajouter une partie à la sélection, ou l'en retirer</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>A</kbd></dt><dd>Sélectionner toute la liste</dd>
    <dt><kbd>Suppr</kbd></dt><dd>Supprimer les parties sélectionnées (barrées jusqu'au compactage), ou les rétablir</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>C</kbd></dt><dd>Copier les parties sélectionnées (PGN dans le presse-papiers)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>V</kbd></dt><dd>Coller à la fin de la base les parties copiées, ou un PGN copié ailleurs</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>1</kbd> · <kbd>Ctrl</kbd>+<kbd>2</kbd></dt><dd>Onglet Parties, onglet Joueurs</dd>
    <dt>Onglet Joueurs</dt><dd><kbd>Entrée</kbd> sur un joueur : passer à ses parties ; un clic sur un tournoi n'en garde que les parties</dd>
    <dt>Molette</dt><dd>Sur l'aperçu : avancer ou reculer dans la partie</dd>
    <dt><kbd>F3</kbd></dt><dd>Rechercher des parties : joueurs, tournoi, lieu, résultat, dates, Elo, ECO, longueur, position</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>F</kbd></dt><dd>Rechercher un joueur ; dans l'onglet Joueurs, filtrer par nom (<kbd>Échap</kbd> revient à la liste)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>F</kbd></dt><dd>Parties qui atteignent la position de l'aperçu (transpositions comprises)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>E</kbd></dt><dd>Saisir une position à rechercher</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>I</kbd></dt><dd>Importer un PGN dans cette base</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>W</kbd></dt><dd>Fermer la fenêtre</dd>
    <dt><kbd>F10</kbd> · <kbd>Alt</kbd>+lettre</dt><dd>Menus</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Tab</kbd> · <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>Tab</kbd></dt><dd>Fenêtre suivante, précédente du programme</dd>
  </dl>
</Dialog>

<style>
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
