<script lang="ts">
  // Fenêtre Partie, façon lichess : l'échiquier au milieu, des zones à gauche, à droite
  // ou en bas (notation, arbre d'ouvertures, référence, moteur), groupées en onglets, déplaçables en
  // faisant glisser leur onglet, redimensionnables et fermables (menu Affichage pour
  // les rouvrir). L'arbre et la référence suivent la position affichée, dans la base
  // de référence (Paramètres ; par défaut la base de la partie). Une nouvelle
  // fenêtre s'ouvre pour chaque partie. La zone Moteur analyse la position
  // affichée quand son interrupteur est mis et qu'elle est visible (Moteurs ›
  // Analyser, Alt+F2) ; la jauge d'évaluation, à gauche de l'échiquier, la suit.
  // Présentation façon lichess : joueurs au-dessus et au-dessous de l'échiquier.
  //
  // Clavier : ← → coup par coup, ↑ / Origine début, ↓ / Fin fin de la ligne,
  // Maj+↑ Maj+↓ variante voisine, F retourner, Page↑ Page↓ partie précédente ou
  // suivante de la base. Menu des variantes : ↑ ↓ choisir, Entrée ou → jouer,
  // Échap ou ← fermer.
  //
  // Enregistrer (Ctrl+S) remplace la partie dans sa base ; Enregistrer sous… (Ctrl+Maj+S)
  // l'ajoute à une base choisie (ou nouvelle) après la fenêtre En-tête. Une partie
  // modifiée non enregistrée fait poser la question avant de fermer la fenêtre ou de
  // passer à une autre partie.
  //
  // Ctrl+C copie la partie affichée en PGN ; Ctrl+V ouvre ici la première partie du
  // presse-papiers (PGN copié ailleurs, ou parties copiées d'une liste), hors de toute base.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import BoardPanel, { GAUGE_W, PLAYER_H } from "$lib/components/game/BoardPanel.svelte";
  import EnginePanel, { scoreText } from "$lib/components/game/EnginePanel.svelte";
  import EnginesDialog from "$lib/components/game/EnginesDialog.svelte";
  import NotationPanel from "$lib/components/game/NotationPanel.svelte";
  import ReferencePanel from "$lib/components/game/ReferencePanel.svelte";
  import TreePanel from "$lib/components/game/TreePanel.svelte";
  import ZoneDock from "$lib/components/game/ZoneDock.svelte";
  import MenuBar, { type Menu } from "$lib/components/shell/MenuBar.svelte";
  import { windowMenu } from "$lib/windowMenu.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import SetupDialog from "$lib/components/shell/SetupDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import ToolButton from "$lib/components/ui/ToolButton.svelte";
  import AnnotationBar from "$lib/components/game/AnnotationBar.svelte";
  import HeaderDialog from "$lib/components/game/HeaderDialog.svelte";
  import ReviewChart, { REVIEW_CHART_H } from "$lib/components/game/ReviewChart.svelte";
  import ReviewDialog from "$lib/components/game/ReviewDialog.svelte";
  import ReviewSummary from "$lib/components/game/ReviewSummary.svelte";
  import { mainLine, matchingPlies, rememberSpeed, reviewNotes } from "$lib/review";
  import { moveParts } from "$lib/chess/notation";
  import {
    annotateGame,
    attachReview,
    getGameReview,
    onGameReview,
    startGameReview,
    stopReview,
    buildPositionIndex,
    clipboardGame,
    copyText,
    createBase,
    deleteGameReview,
    engineAnalyse,
    engineStop,
    focusWindow,
    getDatabaseInfo,
    getGame,
    getLibrary,
    getPositionTree,
    inTauri,
    listEngines,
    onBaseChanged,
    onBaseMoved,
    onBaseRenumbered,
    onEngineAnalysis,
    onEnginesChanged,
    onIndexProgress,
    onSaveRequest,
    openBaseWindow,
    openGameWindow,
    pickSaveFile,
    renumbered,
    saveGame,
    setUnsaved,
    setWindowTitle,
    showHome,
    windowParams,
    writePgnFile,
  } from "$lib/api";
  import { evalText, gamePgn } from "$lib/chess/pgn";
  import { GameSession, blankGame } from "$lib/game/session.svelte";
  import { persistedLayout } from "$lib/layout.svelte";
  import { Zones, zoneIds, zoneTitles, type Dock, type ZoneId } from "$lib/game/zones.svelte";
  import { figurineStyle, MAX_ENGINE_LINES, settings } from "$lib/settings.svelte";
  import type {
    AnalysisEvent,
    BaseSummary,
    EngineConfig,
    EngineScore,
    Game,
    GameHeader,
    GameReviewEvent,
    GameWindowParams,
    Judgment,
    ReviewSettings,
    ReviewView,
    LegalMove,
    PositionTree,
  } from "$lib/chess/types";
  import type { Arrow } from "$lib/components/board/Board.svelte";
  import { moveGlyph, type BoardGlyph } from "$lib/chess/glyphs";
  import { movesLabel, requestPositionSearch } from "$lib/positionSearch";

  const defaults = { boardWidth: 760 };
  const layout = persistedLayout("game", defaults);
  const zones = new Zones();
  const session = new GameSession();
  $effect(() => {
    session.variationMenu = settings.variationMenu;
  });

  // --- Partie affichée ---
  let base = $state<string | null>(null);
  let baseName = $state("");
  let baseGames = $state(0);
  let loading = $state(false);
  let error = $state("");

  function titleOf(g: Game): string {
    const h = g.header;
    // Nouvelle partie, position saisie : leur titre est dans le nom des Blancs.
    if (h.id < 0 && !h.black) return h.white;
    const known = (s: string) => (s && s !== "?" ? s : "");
    const year = h.date.slice(0, 4).replace(/\?/g, "");
    const players = `${known(h.white) || "?"} – ${known(h.black) || "?"}`;
    const ev = known(h.event);
    const event = year && !ev.includes(year) ? [ev, year].filter(Boolean).join(" ") : ev;
    return [players, event, h.id < 0 ? "" : baseName].filter(Boolean).join(" · ");
  }
  $effect(() => {
    const g = session.game;
    if (g) setWindowTitle(titleOf(g));
  });

  async function loadGame(id: number) {
    if (!base) return;
    loading = true;
    try {
      session.load(await getGame(base, id));
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    const p = await windowParams<GameWindowParams>();
    if (p?.base != null && p.id != null) {
      base = p.base;
      await loadGame(p.id);
      getDatabaseInfo(p.base)
        .then((info) => {
          baseName = info.name;
          baseGames = info.games;
          if (session.game) setWindowTitle(titleOf(session.game));
        })
        .catch(() => {});
    } else {
      session.load(blankGame(p?.fen ?? undefined, p?.fen ? "Position saisie" : "Nouvelle partie"));
    }
  });

  const currentId = $derived(session.game && session.game.header.id >= 0 ? session.game.header.id : null);
  const hasPrev = $derived(!!base && currentId !== null && currentId > 0);
  const hasNext = $derived(!!base && currentId !== null && currentId < baseGames - 1);
  const stepGame = (delta: number) => {
    const id = currentId;
    if (id !== null && (delta < 0 ? hasPrev : hasNext)) confirmThen(() => loadGame(id + delta));
  };

  // --- Enregistrement ---
  let headerOpen = $state(false);
  /** « edit » : seulement changer l'en-tête ; « save » : choisir aussi la base et enregistrer. */
  let headerMode = $state<"edit" | "save">("edit");
  let libraryBases = $state<BaseSummary[]>([]);
  let guardOpen = $state(false);
  let saveError = $state("");
  let saveErrorOpen = $state(false);
  let saving = $state(false);
  /** Action retardée par la question « Enregistrer ? » (fermer, autre partie…). */
  let pending: (() => void) | null = null;
  /** Suite à donner une fois la partie enregistrée par la fenêtre En-tête. */
  let afterSave: (() => void) | null = null;
  /** La fenêtre se ferme pour de bon (modifications enregistrées ou abandonnées). */
  let closing = false;

  // Le backend sait quelles fenêtres ont des modifications (question en quittant le programme).
  $effect(() => {
    void setUnsaved(session.edited);
  });

  async function openHeader(mode: "edit" | "save") {
    if (!session.game) return;
    headerMode = mode;
    if (mode === "save") {
      try {
        libraryBases = (await getLibrary()).bases;
      } catch {
        libraryBases = [];
      }
    }
    headerOpen = true;
  }

  /** Écrit la partie dans `target` (remplace `id`, ou ajoute) puis l'affiche telle qu'enregistrée. */
  async function write(target: string, id: number | null, game: Game) {
    saving = true;
    try {
      const saved = await saveGame(target, id, game);
      const fresh = await getGame(target, saved.id);
      if (target !== base) {
        base = target;
        baseName = "";
      }
      session.reload(fresh);
      say(id === null ? `Partie enregistrée (n° ${saved.id + 1})` : "Partie enregistrée");
      // Analyse faite avant l'enregistrement (partie hors base ou modifiée) : gardée avec la partie.
      if (reviewView && !reviewView.saved) {
        attachReview(target, saved.id)
          .then((ok) => ok && void loadReview())
          .catch(() => {});
      } else void loadReview();
      getDatabaseInfo(target)
        .then((info) => {
          baseName = info.name;
          baseGames = info.games;
          if (session.game) setWindowTitle(titleOf(session.game));
        })
        .catch(() => {});
    } finally {
      saving = false;
    }
  }

  /** Ctrl+S : remplace la partie dans sa base ; une partie hors base passe par la fenêtre En-tête. */
  async function save(): Promise<boolean> {
    const game = session.game;
    if (!game || saving) return false;
    if (!base || currentId === null) {
      await openHeader("save");
      return false;
    }
    try {
      await write(base, currentId, game);
      return true;
    } catch (e) {
      showError("Enregistrement impossible", e);
      return false;
    }
  }

  /** Fenêtre En-tête validée : nouvel en-tête, et en mode « save » la partie est ajoutée à la base choisie. */
  async function applyHeader(header: GameHeader, target?: { base: string; create: boolean }) {
    if (headerMode === "edit" || !target || !session.game) {
      session.setHeader(header);
      return;
    }
    const dest = target.create ? (await createBase(target.base)).path : target.base;
    await write(dest, null, { ...session.game, header });
    const next = afterSave;
    afterSave = null;
    next?.();
  }

  /** `action` tout de suite, ou après la question « Enregistrer ? » si la partie a changé. */
  function confirmThen(action: () => void) {
    if (!session.edited) return action();
    pending = action;
    guardOpen = true;
  }
  async function guardSave() {
    guardOpen = false;
    const action = pending;
    pending = null;
    if (!base || currentId === null) {
      afterSave = action;
      await openHeader("save");
    } else if (await save()) {
      action?.();
    }
  }
  function guardDiscard() {
    guardOpen = false;
    const action = pending;
    pending = null;
    action?.();
  }

  onMount(() => {
    if (!inTauri) return;
    let stop: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) =>
        getCurrentWindow().onCloseRequested((e) => {
          if (closing || !session.edited) return;
          e.preventDefault();
          confirmThen(() => {
            closing = true;
            void closeWindow();
          });
        }),
      )
      .then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    return () => {
      gone = true;
      stop?.();
    };
  });

  // --- Base compactée, restaurée, renommée ou supprimée ; enregistrer avant de quitter ---

  /** La partie n'est plus dans sa base : elle reste affichée, hors base, à enregistrer (Ctrl+S). */
  function detach(message: string) {
    const g = session.game;
    if (!g) return;
    base = null;
    baseName = "";
    baseGames = 0;
    session.game = { ...g, header: { ...g.header, id: -1 } };
    session.modified = true;
    say(message);
  }

  onMount(() => {
    const stops = [
      // Compactage : la partie garde sa place sous son nouveau numéro, sauf si elle a été retirée.
      onBaseRenumbered((ev) => {
        const g = session.game;
        if (ev.base !== base || currentId === null || !g) return;
        const id = ev.removed ? renumbered(currentId, ev.removed) : null;
        if (id === null) {
          detach(
            ev.removed
              ? "Base compactée : cette partie n'y est plus (Ctrl+S pour l'enregistrer dans une base)"
              : "Base restaurée depuis une copie : cette partie n'y est plus rattachée (Ctrl+S pour l'enregistrer)",
          );
          return;
        }
        session.game = { ...g, header: { ...g.header, id } };
        getDatabaseInfo(ev.base)
          .then((info) => (baseGames = info.games))
          .catch(() => {});
      }),
      onBaseMoved((ev) => {
        if (settings.referenceBase === ev.from) settings.referenceBase = ev.to ?? "";
        if (ev.from !== base) return;
        if (!ev.to) {
          detach("La base de cette partie a été supprimée (Ctrl+S pour l'enregistrer dans une autre base)");
          return;
        }
        base = ev.to;
        getDatabaseInfo(ev.to)
          .then((info) => {
            baseName = info.name;
            if (session.game) setWindowTitle(titleOf(session.game));
          })
          .catch(() => {});
      }),
      // L'accueil demande d'enregistrer avant de quitter : la fenêtre passe devant si elle
      // doit demander l'en-tête ou la base (partie hors base).
      onSaveRequest(async () => {
        if (!session.edited) return;
        if (!base || currentId === null) {
          const { getCurrentWindow } = await import("@tauri-apps/api/window");
          await focusWindow(getCurrentWindow().label);
        }
        await save();
      }),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  });

  // --- Arbre d'ouvertures et référence : base de référence, position affichée ---
  const refBase = $derived(settings.referenceBase || base);
  let refName = $state("");
  $effect(() => {
    const b = refBase;
    if (!b) return void (refName = "");
    if (b === base && baseName) return void (refName = baseName);
    getDatabaseInfo(b)
      .then((info) => (refName = info.name))
      .catch(() => (refName = b));
  });

  const fen = $derived(session.node?.fen ?? "");
  /** Demi-coups joués depuis le début de la partie jusqu'à la position affichée. */
  const ply = $derived.by(() => {
    let k = 0;
    for (let n: number | null = session.current; n !== null && n > 0; n = session.nodes[n]?.parent ?? null) k++;
    return k;
  });
  const needTree = $derived(zones.shown("tree") || zones.shown("reference"));

  let tree = $state.raw<PositionTree | null>(null);
  let treeError = $state("");
  let treeLoading = $state(false);
  /** L'index des positions de la base de référence n'est pas construit. */
  let indexMissing = $state(false);
  /** Construction de l'index en cours : pourcentage, sinon `null`. */
  let indexPct = $state<number | null>(null);
  /** Augmenté quand la base de référence change (import, index construit) : l'arbre est relu. */
  let treeVersion = $state(0);

  // Une seule demande à la fois ; pendant qu'elle tourne, seule la dernière position
  // demandée est gardée. Le résultat d'une position déjà quittée n'est pas affiché.
  let wanted: { base: string; fen: string } | null = null;
  let pumping = false;
  async function pump() {
    if (pumping) return;
    pumping = true;
    while (wanted) {
      const w: { base: string; fen: string } = wanted;
      wanted = null;
      treeLoading = true;
      try {
        const t = await getPositionTree(w.base, w.fen);
        if (!wanted) {
          tree = t;
          indexMissing = t === null;
          treeError = "";
        }
      } catch (e) {
        if (!wanted) {
          tree = null;
          indexMissing = false;
          treeError = String(e);
        }
      }
    }
    treeLoading = false;
    pumping = false;
  }
  $effect(() => {
    const [b, f] = [refBase, fen];
    void treeVersion;
    if (!needTree || !f || !b) return;
    wanted = { base: b, fen: f };
    void pump();
  });

  onMount(() => {
    const stops = [
      onBaseChanged((b) => {
        if (b === refBase) treeVersion++;
      }),
      onIndexProgress((p) => {
        if (p.base !== refBase) return;
        indexPct = p.finished ? null : Math.floor((p.done * 100) / Math.max(1, p.total));
        if (p.finished) treeVersion++;
      }),
    ];
    return () => stops.forEach((s) => s.then((stop) => stop()));
  });

  async function buildIndex() {
    if (!refBase) return;
    indexPct = 0;
    try {
      await buildPositionIndex(refBase);
    } catch (e) {
      treeError = String(e);
    } finally {
      indexPct = null;
      treeVersion++;
    }
  }

  const treeMessage = $derived(
    !refBase
      ? "Pas de base de référence : choisissez-en une dans les Paramètres (Bases), ou ouvrez une partie d'une base."
      : treeError
        ? `Arbre indisponible : ${treeError}`
        : "",
  );

  // --- Moteur : analyse de la position affichée, interrupteur mis et zone visible ---
  let engines = $state<EngineConfig[]>([]);
  let analysis = $state.raw<AnalysisEvent | null>(null);
  let engineError = $state("");
  /** Augmenté quand la liste des moteurs change ou pour relancer : la demande est renvoyée. */
  let engineVersion = $state(0);
  let enginesOpen = $state(false);
  const engineId = $derived(engines.some((e) => e.id === settings.engine) ? settings.engine : (engines[0]?.id ?? ""));
  const engineShown = $derived(zones.shown("engine"));
  /** Interrupteur de la zone Moteur (propre à la fenêtre, arrêté à l'ouverture, comme lichess). */
  let engineOn = $state(false);
  /** Le moteur analyse : interrupteur mis, zone affichée, un moteur configuré. */
  const engineRunning = $derived(engineOn && engineShown && !!engineId);

  /** Moteurs › Analyser, Alt+F2 : lance l'analyse (zone ouverte au besoin) ou l'arrête. */
  function toggleAnalysis() {
    if (engineRunning) {
      engineOn = false;
      return;
    }
    zones.open("engine");
    engineOn = true;
  }

  /** Évaluation de la position affichée (du point de vue des Blancs), pour la jauge. */
  const evaluation = $derived.by((): EngineScore | null => {
    const a = analysis;
    if (!a || a.fen !== fen || a.engine !== engineId || a.error) return null;
    if (a.end === "pat") return { cp: 0 };
    // Mat sur l'échiquier : le camp au trait est mat.
    if (a.end === "mat") return { mate: fen.split(" ")[1] === "w" ? -1 : 1 };
    return a.lines[0]?.score ?? null;
  });
  const evaluationLabel = $derived(
    analysis?.end === "mat" && evaluation ? "mat" : analysis?.end === "pat" && evaluation ? "pat" : evaluation ? scoreText(evaluation) : "",
  );

  async function loadEngines() {
    try {
      engines = await listEngines();
    } catch (e) {
      engineError = String(e);
    }
  }
  onMount(() => {
    void loadEngines();
    const stops = [
      onEngineAnalysis((ev) => (analysis = ev)),
      onEnginesChanged(() => {
        void loadEngines();
        engineVersion++;
      }),
    ];
    return () => {
      stops.forEach((s) => s.then((stop) => stop()));
      if (engineStarted) void engineStop();
    };
  });

  // Une demande par position ; le backend arrête la recherche précédente.
  // Interrupteur coupé, zone masquée (fermée ou onglet caché) : le moteur est arrêté.
  let engineStarted = false;
  $effect(() => {
    const [id, f, lines] = [engineId, fen, settings.engineLines];
    void engineVersion;
    if (engineRunning && f) {
      engineStarted = true;
      engineError = "";
      engineAnalyse(id, f, lines).catch((e) => (engineError = String(e)));
    } else if (engineStarted) {
      engineStarted = false;
      analysis = null;
      void engineStop();
    }
  });

  const setEngineLines = (n: number) => (settings.engineLines = Math.max(1, Math.min(MAX_ENGINE_LINES, n)));

  /** Joue les coups d'une ligne du moteur (ajoutés en variante s'ils manquent). */
  function playLine(moves: LegalMove[]) {
    session.go(session.insertLine(moves));
  }
  function insertLine(moves: LegalMove[]) {
    const before = session.nodes.length;
    session.insertLine(moves);
    say(session.nodes.length > before ? "Ligne ajoutée en variante" : "Cette ligne est déjà dans la partie");
  }

  // --- Analyse de toute la partie (étape 25) : courbe sous l'échiquier, bilan sous la notation ---
  let reviewView = $state.raw<ReviewView | null>(null);
  let reviewProgress = $state.raw<GameReviewEvent | null>(null);
  let reviewDialogOpen = $state(false);
  /** Courbe et bilan affichés (le × de la courbe les masque). */
  let reviewShown = $state(true);
  /** Les annotations de l'analyse ont été ajoutées à la partie affichée. */
  let reviewAnnotated = $state(false);
  let reviewSettings: ReviewSettings | null = null;
  const mainNodes = $derived(mainLine(session.nodes));
  const reviewing = $derived(!!reviewProgress && !reviewProgress.finished);
  const reviewValid = $derived(reviewView ? matchingPlies(reviewView, session.nodes, mainNodes) : 0);
  const showReview = $derived(reviewShown && (reviewing || !!reviewView));
  /** Demi-coup affiché, s'il est sur la ligne principale. */
  const reviewPly = $derived.by(() => {
    const k = mainNodes.indexOf(session.current);
    return k < 0 ? null : k;
  });
  /** Jugements de l'analyse, par nœud de la ligne principale (coups encore identiques). */
  const reviewMarks = $derived.by(() => {
    const marks = new Map<number, Judgment>();
    if (!reviewView || !showReview) return marks;
    reviewView.review.positions.forEach((p, k) => {
      if (p.judgment && k > 0 && k <= reviewValid) marks.set(mainNodes[k], p.judgment);
    });
    return marks;
  });

  /**
   * Flèche bleue du meilleur coup : celui du moteur en marche ; sinon, dans une partie
   * analysée, avant un coup jugé (imprécision, erreur, gaffe), le coup qui était meilleur.
   */
  const bestArrows = $derived.by((): Arrow[] => {
    if (!settings.bestArrow) return [];
    if (engineRunning) {
      const a = analysis;
      const m = a && a.fen === fen && a.engine === engineId && !a.error ? a.lines[0]?.moves[0] : undefined;
      return m ? [{ from: m.from, to: m.to, brush: "blue" }] : [];
    }
    const k = reviewPly;
    if (!reviewView || !showReview || k === null || k >= reviewValid) return [];
    const best = reviewView.review.positions[k + 1]?.judgment ? reviewView.review.positions[k]?.best : undefined;
    return best ? [{ from: best.from, to: best.to, brush: "blue" }] : [];
  });

  /** Appréciation du coup affiché, sur son arrivée (Paramètres : signes d'appréciation sur l'échiquier). */
  const boardGlyph = $derived.by((): BoardGlyph | null => {
    const node = session.node;
    if (!settings.boardGlyphs || !node || session.current === 0) return null;
    return moveGlyph(node.uci.slice(2, 4), node.nags, reviewMarks.get(session.current));
  });

  /** Relit l'analyse enregistrée de la partie affichée. */
  async function loadReview() {
    const [b, id] = [base, currentId];
    if (!b || id === null) return;
    try {
      const v = await getGameReview(b, id);
      if (b === base && id === currentId && !reviewing) reviewView = v;
    } catch {
      /* pas d'analyse lisible : rien à afficher */
    }
  }
  // Autre partie : son analyse enregistrée, s'il y en a une.
  let reviewKey = "";
  $effect(() => {
    const key = `${base}#${currentId}`;
    if (key === reviewKey) return;
    reviewKey = key;
    reviewView = null;
    reviewAnnotated = false;
    if (reviewProgress && !reviewProgress.finished) void stopReview();
    reviewProgress = null;
    void loadReview();
  });

  function openReviewDialog() {
    if (reviewing) return;
    void loadEngines();
    reviewDialogOpen = true;
  }

  async function startReview(s: ReviewSettings) {
    const game = session.game;
    if (!game) return;
    const moves = mainNodes.slice(1).map((n) => session.nodes[n].uci);
    reviewSettings = s;
    reviewShown = true;
    reviewAnnotated = false;
    reviewProgress = { done: 0, total: moves.length + 1, elapsedMs: 0, finished: false };
    try {
      await startGameReview(base, currentId, game.fen ?? null, moves, s);
    } catch (e) {
      reviewProgress = null;
      showError("Analyse impossible", e);
    }
  }

  onMount(() => {
    const stop = onGameReview((ev) => {
      reviewProgress = ev;
      if (ev.view) reviewView = ev.view;
      if (!ev.finished) return;
      if (ev.error) {
        if (ev.error !== "Analyse arrêtée.") showError("Analyse impossible", ev.error);
        reviewView = null;
        void loadReview();
      } else {
        say(ev.view?.saved ? "Analyse terminée et enregistrée dans la base" : "Analyse terminée (elle sera enregistrée avec la partie)");
        const s = reviewSettings;
        if (s && s.seconds === 0) rememberSpeed(engines.find((e) => e.id === s.engine), s.threads, ev.total, ev.elapsedMs, s.profile);
      }
    });
    return () => {
      void stop.then((f) => f());
    };
  });

  /**
   * Efface l'analyse affichée : arrêt si elle tourne, attente de la fenêtre, et analyse
   * enregistrée de la partie affichée (s'il y en a une).
   */
  async function clearReview() {
    if (reviewing) await stopReview();
    reviewView = null;
    reviewAnnotated = false;
    reviewProgress = null;
    try {
      await deleteGameReview(base || null, currentId);
    } catch (e) {
      showError("Suppression de l'analyse impossible", e);
    }
    say("Analyse effacée");
  }

  /** Après une suppression du menu : si la partie n'a plus d'annotation (ou tout a été effacé), l'analyse part aussi. */
  function onStripped(all: boolean) {
    if (!reviewView) return;
    const left = session.contents();
    if (all || (!left.variations && !left.comments && !left.nags)) void clearReview();
  }

  /** Ajoute à la partie les annotations de l'analyse ; à enregistrer ensuite (Ctrl+S). */
  async function annotateFromReview() {
    const game = session.game;
    const view = reviewView;
    if (!game || !view) return;
    const notes = reviewNotes(view).filter((n) => n.ply <= reviewValid);
    if (!notes.length) return say("Aucun coup jugé à annoter");
    try {
      const annotated = await annotateGame(game, notes);
      session.replaceNodes(annotated.nodes);
      reviewAnnotated = true;
      say(`${notes.length} coup${notes.length > 1 ? "s annotés" : " annoté"} : Ctrl+S pour enregistrer la partie`);
    } catch (e) {
      showError("Annotations impossibles", e);
    }
  }

  /** Bilan : coup suivant de cette sorte pour ce joueur (en boucle). */
  function nextJudged(white: boolean, j: Judgment) {
    const view = reviewView;
    if (!view) return;
    const plies = view.review.positions
      .map((p, k) => (p.judgment === j && k > 0 && k <= reviewValid && session.nodes[mainNodes[k]]?.white === white ? k : -1))
      .filter((k) => k > 0);
    if (!plies.length) return;
    const from = reviewPly ?? 0;
    session.go(mainNodes[plies.find((k) => k > from) ?? plies[0]]);
  }

  const reviewMoveLabel = (k: number) => {
    const n = session.nodes[mainNodes[k]];
    return n ? moveParts(n.number, n.white, n.san, "unicode").map((p) => p.text).join("") : "";
  };

  // --- Presse-papiers ---
  let flash = $state("");
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string) {
    flash = text;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flash = ""), 2500);
  }
  async function copyFen() {
    const fen = session.node?.fen;
    if (!fen) return;
    try {
      await navigator.clipboard.writeText(fen);
      say("Position copiée (FEN)");
    } catch {
      say("Impossible de copier la position");
    }
  }

  /** Ctrl+C : la partie affichée, en PGN, dans le presse-papiers. */
  async function copyGame() {
    const game = session.game;
    if (!game) return;
    try {
      await copyText(gamePgn(game));
      say("Partie copiée (PGN)");
    } catch (e) {
      showError("Copie impossible", e);
    }
  }

  /** Ctrl+V : ouvre ici la première partie du presse-papiers (après la question « Enregistrer ? »). */
  function pasteGame() {
    confirmThen(async () => {
      try {
        const r = await clipboardGame();
        session.load({ ...r.game, header: { ...r.game.header, id: -1 } });
        error = "";
        say(r.games > 1 ? `${r.games} parties dans le presse-papiers : la première est ouverte` : "Partie collée");
      } catch (e) {
        showError("Collage impossible", e);
      }
    });
  }

  /** Évaluations de l'analyse pour l'export (`[%eval …]`), par nœud de la ligne principale encore identique. */
  function reviewEvals(): Map<number, string> | undefined {
    const view = reviewView;
    if (!view) return undefined;
    const out = new Map<number, string>();
    view.review.positions.forEach((p, k) => {
      const text = k > 0 && k <= reviewValid && !p.end ? evalText(p) : undefined;
      if (text !== undefined) out.set(mainNodes[k], text);
    });
    return out;
  }

  /** Exporte la partie affichée (avec ses changements) dans un fichier PGN. */
  async function exportGame() {
    const game = session.game;
    if (!game) return;
    const h = game.header;
    const known = (s: string) => (s && s !== "?" ? s : "");
    const name = h.id < 0 && !h.black ? h.white : [known(h.white), known(h.black)].filter(Boolean).join(" - ");
    const path = await pickSaveFile("Exporter la partie en PGN", `${name.replace(/[\\/:*?"<>|]+/g, " ").trim() || "partie"}.pgn`);
    if (!path) return;
    try {
      await writePgnFile(path, gamePgn(game, settings.exportEvals ? reviewEvals() : undefined));
      say(`Partie exportée dans ${path.split(/[\\/]/).pop()}`);
    } catch (e) {
      showError("Export impossible", e);
    }
  }

  let errorTitle = $state("Enregistrement impossible");
  function showError(title: string, e: unknown) {
    errorTitle = title;
    saveError = String(e);
    saveErrorOpen = true;
  }

  async function closeWindow() {
    if (!inTauri) return goto("/");
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }

  // --- Dialogues et menus ---
  let settingsOpen = $state(false);
  let setupOpen = $state(false);
  let helpOpen = $state(false);
  let menubar: MenuBar;
  let notationPanel = $state<ReturnType<typeof NotationPanel>>();
  const hasGame = $derived(!!session.game);

  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Nouvelle partie", shortcut: "Ctrl+N", run: () => openGameWindow({}) },
        { label: "Accueil", run: showHome },
        "separator",
        { label: session.blank ? "Enregistrer…" : "Enregistrer", shortcut: "Ctrl+S", run: () => void save(), disabled: !hasGame || saving },
        { label: "Enregistrer sous…", shortcut: "Ctrl+Maj+S", run: () => void openHeader("save"), disabled: !hasGame || saving },
        { label: "Exporter la partie en PGN…", run: () => void exportGame(), disabled: !hasGame },
        "separator",
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
        "separator",
        { label: "Fermer la fenêtre", shortcut: "Ctrl+W", run: closeWindow },
      ],
    },
    {
      label: "Édition",
      items: [
        { label: "Copier la partie (PGN)", shortcut: "Ctrl+C", run: () => void copyGame(), disabled: !hasGame },
        { label: "Coller une partie (PGN)", shortcut: "Ctrl+V", run: pasteGame },
        "separator",
        { label: "Copier la position (FEN)", shortcut: "Ctrl+Maj+C", run: copyFen, disabled: !hasGame },
      ],
    },
    {
      label: "Partie",
      items: [
        { label: "Partie précédente de la base", shortcut: "Page↑", run: () => stepGame(-1), disabled: !hasPrev },
        { label: "Partie suivante de la base", shortcut: "Page↓", run: () => stepGame(1), disabled: !hasNext },
        "separator",
        { label: "Début", shortcut: "Origine", run: session.start, disabled: session.atStart },
        { label: "Coup précédent", shortcut: "←", run: session.back, disabled: session.atStart },
        { label: "Coup suivant", shortcut: "→", run: session.forward, disabled: session.atEnd },
        { label: "Fin de la ligne", shortcut: "Fin", run: session.end, disabled: session.atEnd },
        { label: "Variante précédente", shortcut: "Maj+↑", run: () => session.sibling(-1), disabled: !hasGame },
        { label: "Variante suivante", shortcut: "Maj+↓", run: () => session.sibling(1), disabled: !hasGame },
        { label: "Reprendre le coup", shortcut: settings.rightClickUndo ? "Clic droit" : undefined, run: session.undo, disabled: session.atStart },
        {
          label: "Clic droit pour reprendre le coup",
          run: () => (settings.rightClickUndo = !settings.rightClickUndo),
          checked: settings.rightClickUndo,
        },
        { label: "Commentaire après le coup…", shortcut: "Ctrl+A", run: () => notationPanel?.editComment(), disabled: !hasGame },
        { label: "Commentaire avant le coup…", shortcut: "Ctrl+Maj+A", run: () => notationPanel?.editCommentBefore(), disabled: !hasGame || session.current === 0 },
        { label: "Replier toutes les variantes", run: session.foldAll, disabled: !hasGame },
        { label: "Déplier toutes les variantes", run: session.unfoldAll, disabled: session.folded.size === 0 },
        "separator",
        { label: "En-tête de la partie…", shortcut: "Ctrl+H", run: () => void openHeader("edit"), disabled: !hasGame },
        { label: "Saisir une position…", shortcut: "Ctrl+E", run: () => (setupOpen = true) },
        {
          label: "Rechercher cette position dans la base",
          shortcut: "Ctrl+Maj+F",
          run: searchInBase,
          disabled: !base || !session.node,
        },
        { label: "Retourner l'échiquier", shortcut: "F", run: session.flip },
      ],
    },
    {
      label: "Affichage",
      items: [
        ...zoneIds.map((id) => ({ label: zoneTitles[id], run: () => zones.toggle(id), checked: zones.visible(id) })),
        "separator",
        {
          label: "Barre des signes d'annotation",
          run: () => (settings.annotationBar = !settings.annotationBar),
          checked: settings.annotationBar,
        },
        "separator",
        { label: "Notation en colonnes", run: () => (settings.notation = "columns"), checked: settings.notation === "columns" },
        { label: "Notation en ligne", run: () => (settings.notation = "inline"), checked: settings.notation === "inline" },
        "separator",
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        {
          label: "Réinitialiser la disposition",
          run: () => {
            layout.reset();
            zones.reset();
          },
        },
      ],
    },
    {
      label: "Moteurs",
      items: [
        { label: "Analyser", shortcut: "Alt+F2", run: toggleAnalysis, checked: engineRunning },
        { label: "Flèche du meilleur coup", run: () => (settings.bestArrow = !settings.bestArrow), checked: settings.bestArrow },
        "separator",
        { label: "Analyser la partie…", run: openReviewDialog, disabled: !hasGame || reviewing || mainNodes.length < 2 },
        { label: "Arrêter l'analyse de la partie", run: () => void stopReview(), disabled: !reviewing },
        {
          label: "Courbe et bilan de l'analyse",
          run: () => (reviewShown = !reviewShown),
          checked: showReview,
          disabled: !reviewView && !reviewing,
        },
        "separator",
        { label: "Gérer les moteurs…", run: () => (enginesOpen = true) },
        ...(engines.length ? (["separator"] as const) : []),
        ...engines.map((e) => ({ label: e.name, run: () => (settings.engine = e.id), checked: e.id === engineId })),
        "separator",
        { label: "Une ligne de plus", run: () => setEngineLines(settings.engineLines + 1), disabled: settings.engineLines >= MAX_ENGINE_LINES },
        { label: "Une ligne de moins", run: () => setEngineLines(settings.engineLines - 1), disabled: settings.engineLines <= 1 },
      ],
    },
    windowMenu(),
    {
      label: "Aide",
      items: [{ label: "Raccourcis clavier", shortcut: "F1", run: () => (helpOpen = true) }],
    },
  ]);

  // --- Clavier ---
  function onKeydownCapture(e: KeyboardEvent) {
    if (!session.choice || e.ctrlKey || e.altKey || e.metaKey) return;
    if ((e.target as Element | null)?.closest?.("dialog, [role='menubar']")) return;
    const actions: Record<string, () => void> = {
      ArrowDown: () => session.moveChoice(1),
      ArrowUp: () => session.moveChoice(-1),
      Enter: () => session.confirm(),
      ArrowRight: () => session.confirm(),
      ArrowLeft: session.cancelChoice,
      Escape: session.cancelChoice,
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    }
  }

  /** Ouvre (ou ramène) la fenêtre de la base, filtrée sur la position affichée. */
  function searchInBase() {
    const node = session.node;
    if (!base || !node) return;
    void requestPositionSearch(base, node.fen, movesLabel(session.nodes, session.current));
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const combo = (ctrl ? "Ctrl+" : "") + (e.shiftKey && ctrl ? "Shift+" : "") + e.key;
    // Avant F10 (barre de menus). Touche Menu ou Maj+F10 : menu de la notation, sous le coup affiché.
    if (e.key === "ContextMenu" || (e.shiftKey && !ctrl && e.key === "F10")) {
      e.preventDefault();
      notationPanel?.openMenu();
      return;
    }
    const global: Record<string, () => void> = {
      "Ctrl+n": () => openGameWindow({}),
      "Ctrl+e": () => (setupOpen = true),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+Shift+C": copyFen,
      "Ctrl+s": () => void save(),
      "Ctrl+Shift+S": () => void openHeader("save"),
      "Ctrl+Shift+s": () => void openHeader("save"),
      "Ctrl+h": () => void openHeader("edit"),
      // Dans un champ de saisie, Ctrl+A, Ctrl+C et Ctrl+V gardent leur sens.
      ...(t?.closest("input, textarea, select, [contenteditable]")
        ? {}
        : {
            "Ctrl+a": () => notationPanel?.editComment(),
            "Ctrl+Shift+A": () => notationPanel?.editCommentBefore(),
            "Ctrl+Shift+a": () => notationPanel?.editCommentBefore(),
            "Ctrl+v": pasteGame,
            // Du texte sélectionné (un commentaire…) est copié tel quel.
            ...(window.getSelection()?.toString() ? {} : { "Ctrl+c": () => void copyGame() }),
          }),
      "Ctrl+Shift+F": searchInBase,
      "Ctrl+Shift+f": searchInBase,
      "Ctrl+w": closeWindow,
      F1: () => (helpOpen = true),
      F10: () => menubar.focusMenu(),
    };
    if (global[combo]) {
      e.preventDefault();
      global[combo]();
      return;
    }
    if (e.altKey && !ctrl && e.key === "F2") {
      e.preventDefault();
      toggleAnalysis();
      return;
    }
    if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
      return;
    }
    if (t?.closest("input, textarea, select, [contenteditable]") || ctrl || e.altKey) return;
    const key = (e.shiftKey && e.key.startsWith("Arrow") ? "Shift+" : "") + e.key;
    const actions: Record<string, (() => void) | undefined> = {
      ArrowLeft: session.back,
      ArrowRight: session.forward,
      ArrowUp: session.start,
      ArrowDown: session.end,
      Home: session.start,
      End: session.end,
      "Shift+ArrowUp": () => session.sibling(-1),
      "Shift+ArrowDown": () => session.sibling(1),
      f: session.flip,
      F: session.flip,
      PageUp: () => stepGame(-1),
      PageDown: () => stepGame(1),
    };
    const action = actions[key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // --- Disposition : l'échiquier sur toute la hauteur, au milieu quand il y a des zones des deux côtés ---
  let bodyW = $state(0);
  let bodyH = $state(0);
  const CONTROLS = 34; // boutons sous l'échiquier et marges
  // Bandeaux des joueurs au-dessus et au-dessous, jauge à gauche : l'échiquier reste carré.
  const BOARD_EXTRA_H = 2 * PLAYER_H;
  const SIDE_MIN = 300;
  const BOTTOM_MIN = 120;
  const TOP_MIN = 240;
  const left = $derived(zones.layout.left.length > 0);
  const right = $derived(zones.layout.right.length > 0);
  const bottom = $derived(zones.layout.bottom.length > 0);
  const bottomMax = $derived(Math.max(BOTTOM_MIN, bodyH - TOP_MIN));
  const bottomH = $derived(bottom ? Math.max(BOTTOM_MIN, Math.min(zones.layout.bottomHeight, bottomMax)) : 0);
  const topH = $derived(Math.max(0, bodyH - (bottom ? bottomH + 1 : 0)));
  const boardMax = $derived(
    Math.max(
      280,
      Math.min(
        bodyW - ((left ? 1 : 0) + (right ? 1 : 0)) * SIDE_MIN,
        topH - CONTROLS - BOARD_EXTRA_H - (showReview ? REVIEW_CHART_H : 0) + GAUGE_W + 16,
      ),
    ),
  );
  const boardW = $derived(Math.max(280, Math.min(layout.value.boardWidth, boardMax)));

  const dropping = (dock: Dock) => {
    const t = zones.drag?.target;
    return t?.kind === "place" && t.dock === dock;
  };

  const message = $derived(error ? `Impossible d'ouvrir la partie : ${error}` : loading && !session.game ? "Ouverture de la partie…" : "");
</script>

<svelte:window onkeydown={onKeydown} onkeydowncapture={onKeydownCapture} />

<div class="window">
  <header class="window-top">
    <MenuBar bind:this={menubar} {menus} />
    <div class="toolbar" role="toolbar" aria-label="Outils">
      <ToolButton icon="home" label="Accueil" text="wide" title="Revenir à l'accueil (liste des bases)" onclick={showHome} />
      <ToolButton
        icon="base"
        label="Ouvrir la base"
        short="Base"
        text="wide"
        title={base ? `Ouvrir la fenêtre de la base${baseName ? ` « ${baseName} »` : ""}` : "Ouvrir la base de la partie (partie hors base)"}
        disabled={!base}
        onclick={() => base && void openBaseWindow(base)}
      />
      <ToolButton icon="up" label="Partie précédente de la base" shortcut="Page↑" disabled={!hasPrev} onclick={() => stepGame(-1)} />
      <ToolButton icon="down" label="Partie suivante de la base" shortcut="Page↓" disabled={!hasNext} onclick={() => stepGame(1)} />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton icon="newGame" label="Nouvelle partie" shortcut="Ctrl+N" title="Nouvelle partie dans une autre fenêtre" onclick={() => openGameWindow({})} />
      <ToolButton
        icon="save"
        label={session.blank ? "Enregistrer…" : "Enregistrer"}
        text="wide"
        shortcut="Ctrl+S"
        title={base && currentId !== null ? "Enregistrer la partie dans sa base (la remplace)" : "Enregistrer la partie dans une base"}
        disabled={!hasGame || saving}
        onclick={() => void save()}
      />
      <ToolButton
        icon="saveAs"
        label="Enregistrer sous…"
        shortcut="Ctrl+Maj+S"
        title="Enregistrer sous : ajouter la partie à une base choisie ou nouvelle"
        disabled={!hasGame || saving}
        onclick={() => void openHeader("save")}
      />
      <ToolButton icon="header" label="En-tête de la partie…" shortcut="Ctrl+H" disabled={!hasGame} onclick={() => void openHeader("edit")} />
      <ToolButton icon="export" label="Exporter la partie en PGN…" disabled={!hasGame} onclick={() => void exportGame()} />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton icon="copy" label="Copier la partie (PGN)" shortcut="Ctrl+C" disabled={!hasGame} onclick={() => void copyGame()} />
      <ToolButton icon="paste" label="Coller une partie (PGN)" shortcut="Ctrl+V" onclick={pasteGame} />
      <ToolButton icon="fen" label="Copier la position (FEN)" shortcut="Ctrl+Maj+C" disabled={!hasGame} onclick={copyFen} />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton icon="flip" label="Retourner l'échiquier" shortcut="F" onclick={session.flip} />
      <ToolButton icon="board" label="Saisir une position…" shortcut="Ctrl+E" onclick={() => (setupOpen = true)} />
      <ToolButton
        icon="findPosition"
        label="Rechercher cette position dans la base"
        shortcut="Ctrl+Maj+F"
        disabled={!base || !session.node}
        onclick={searchInBase}
      />
      <span class="tool-sep" aria-hidden="true"></span>
      <ToolButton
        icon="engine"
        label="Analyser la position"
        short="Moteur"
        text="wide"
        shortcut="Alt+F2"
        title={engineRunning ? "Arrêter le moteur" : "Lancer le moteur sur la position affichée (zone Moteur)"}
        pressed={engineRunning}
        onclick={toggleAnalysis}
      />
      <ToolButton
        icon="review"
        label={reviewing ? "Analyse de la partie en cours…" : "Analyser la partie…"}
        short="Analyser la partie"
        text="wide"
        title={reviewing ? "Analyse de la partie en cours" : "Analyser toute la partie : courbe, bilan, imprécisions, erreurs et gaffes"}
        disabled={!hasGame || reviewing || mainNodes.length < 2}
        onclick={openReviewDialog}
      />

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
    {#if settings.annotationBar}
      <AnnotationBar {session} style={figurineStyle()} oncomment={() => notationPanel?.editComment()} />
    {/if}
  </header>

  <main class="window-body zones-body" bind:clientWidth={bodyW} bind:clientHeight={bodyH}>
    <div class="top" style:height={bottom ? `${topH}px` : null}>
      <!-- Zones des deux côtés : elles ont la même largeur, l'échiquier est au milieu ;
           ses deux barres règlent sa largeur (de part et d'autre, donc deux fois plus vite). -->
      {#if left}
        <div class="side left">
          <ZoneDock {zones} dock="left" length={topH} content={zone} />
        </div>
        <Splitter
          orientation="vertical"
          after
          scale={right ? 2 : 1}
          bind:size={layout.value.boardWidth}
          min={280}
          max={boardMax}
          defaultSize={defaults.boardWidth}
          label="Largeur de l'échiquier"
        />
      {/if}
      <div class="board" class:alone={!left && !right} style:width={left || right ? `${boardW}px` : null}>
        <BoardPanel
          {session}
          gauge={engineRunning && !engineError}
          {evaluation}
          {evaluationLabel}
          below={showReview ? reviewBand : undefined}
          hints={bestArrows}
          appraisal={boardGlyph}
        />
      </div>
      {#if right}
        <Splitter
          orientation="vertical"
          scale={left ? 2 : 1}
          bind:size={layout.value.boardWidth}
          min={280}
          max={boardMax}
          defaultSize={defaults.boardWidth}
          label="Largeur de l'échiquier"
        />
        <div class="side right">
          <ZoneDock {zones} dock="right" length={topH} content={zone} />
        </div>
      {/if}
    </div>
    {#if bottom}
      <Splitter
        orientation="horizontal"
        after
        bind:size={zones.layout.bottomHeight}
        min={BOTTOM_MIN}
        max={bottomMax}
        defaultSize={260}
        label="Hauteur des zones du bas"
      />
      <div class="bottom" style:height="{bottomH}px">
        <ZoneDock {zones} dock="bottom" length={bodyW} content={zone} />
      </div>
    {/if}
    {#if zones.drag}
      {#if !left}
        <div class="strip left" class:on={dropping("left")} data-drop="empty" data-dock="left">À gauche</div>
      {/if}
      {#if !right}
        <div class="strip right" class:on={dropping("right")} data-drop="empty" data-dock="right">À droite</div>
      {/if}
      {#if !bottom}
        <div class="strip bottom" class:on={dropping("bottom")} data-drop="empty" data-dock="bottom">En bas</div>
      {/if}
    {/if}
  </main>

  {#if zones.drag}
    <div class="ghost" style:left="{zones.drag.x + 12}px" style:top="{zones.drag.y + 10}px" aria-hidden="true">
      {zoneTitles[zones.drag.id]}
    </div>
  {/if}

  <footer class="statusbar" aria-label="Barre d'état">
    <span class="cell">{baseName ? baseName : session.blank ? "Partie hors base" : ""}</span>
    <span class="cell tabular">{#if currentId !== null && baseGames}Partie {(currentId + 1).toLocaleString("fr-FR")} sur {baseGames.toLocaleString("fr-FR")}{/if}</span>
    <span class="cell">{session.edited ? "Modifications non enregistrées" : ""}</span>
    <span class="cell grow" aria-live="polite">{flash}</span>
  </footer>
</div>

{#snippet missingIndex()}
  <div class="missing">
    <p>L'index des positions de « {refName || refBase} » n'est pas encore construit : il sert à l'arbre d'ouvertures et à la zone Référence.</p>
    {#if indexPct !== null}
      <p class="muted">Construction de l'index : {indexPct} %</p>
    {:else}
      <button class="link" onclick={buildIndex}>Construire l'index maintenant</button>
    {/if}
  </div>
{/snippet}

{#snippet reviewBand()}
  <ReviewChart
    view={reviewView}
    progress={reviewProgress}
    current={reviewPly}
    valid={reviewValid}
    moveLabel={reviewMoveLabel}
    onply={(k) => session.go(mainNodes[Math.min(k, mainNodes.length - 1)])}
    onannotate={() => void annotateFromReview()}
    onredo={openReviewDialog}
    onstop={() => void stopReview()}
    onclose={() => (reviewShown = false)}
    annotated={reviewAnnotated}
  />
{/snippet}

{#snippet reviewFooter()}
  {#if reviewView && session.game}
    <ReviewSummary review={reviewView.review} white={session.game.header.white} black={session.game.header.black} onnext={nextJudged} />
  {/if}
{/snippet}

{#snippet zone(id: ZoneId)}
  {#if id === "notation"}
    <NotationPanel
      bind:this={notationPanel}
      {session}
      marks={reviewMarks}
      footer={reviewView && showReview ? reviewFooter : undefined}
      hasReview={!!reviewView}
      onstripped={onStripped}
      {message}
      error={!!error}
      notation={settings.notation}
      menuExtra={[
        { label: "Copier la position (FEN)", shortcut: "Ctrl+Maj+C", run: copyFen },
        { label: "Rechercher cette position dans la base", shortcut: "Ctrl+Maj+F", run: searchInBase, disabled: !base },
      ]}
    />
  {:else if id === "engine"}
    <EnginePanel
      {engines}
      engine={engineId}
      lines={settings.engineLines}
      {fen}
      {analysis}
      error={engineError}
      on={engineOn}
      ontoggle={() => (engineOn = !engineOn)}
      onengine={(e) => (settings.engine = e)}
      onlines={setEngineLines}
      onplay={playLine}
      oninsert={insertLine}
      onmanage={() => (enginesOpen = true)}
      onrestart={() => engineVersion++}
    />
  {:else if indexMissing && !treeMessage}
    {@render missingIndex()}
  {:else if id === "tree"}
    <TreePanel
      {tree}
      white={fen.split(" ")[1] !== "b"}
      {ply}
      message={treeMessage}
      loading={treeLoading}
      onplay={(m) => session.play(m)}
    />
  {:else}
    <ReferencePanel
      base={refBase}
      baseName={refName}
      {fen}
      {tree}
      message={treeMessage}
      onopen={(id) => refBase && openGameWindow({ base: refBase, id })}
      onmessage={say}
      onerror={showError}
    />
  {/if}
{/snippet}

<SettingsDialog bind:open={settingsOpen} />
<ReviewDialog
  bind:open={reviewDialogOpen}
  mode="game"
  {engines}
  positions={mainNodes.length}
  onstart={(s) => void startReview(s)}
  onmanage={() => {
    reviewDialogOpen = false;
    enginesOpen = true;
  }}
/>
<EnginesDialog
  bind:open={enginesOpen}
  selected={engineId}
  onsaved={(list, shown) => {
    engines = list;
    if (shown) settings.engine = shown;
    engineVersion++;
  }}
/>
<SetupDialog
  bind:open={setupOpen}
  initial={session.node?.fen}
  onapply={(fen) => confirmThen(() => session.load(blankGame(fen, "Position saisie")))}
/>

{#if session.game}
  <HeaderDialog
    bind:open={headerOpen}
    header={session.game.header}
    {base}
    chooseBase={headerMode === "save"}
    bases={libraryBases}
    title={headerMode === "save" ? "Enregistrer la partie dans une base" : "En-tête de la partie"}
    applyLabel={headerMode === "save" ? "Enregistrer" : "OK"}
    onapply={applyHeader}
  />
{/if}

<Dialog title="Partie modifiée" bind:open={guardOpen} width="28rem" closeLabel="Annuler" closeVariant="secondary">
  <p>Les modifications de cette partie ne sont pas enregistrées. Les enregistrer ?</p>
  {#snippet actions()}
    <Button variant="primary" onclick={guardSave}>Enregistrer</Button>
    <Button onclick={guardDiscard}>Ne pas enregistrer</Button>
  {/snippet}
</Dialog>

<Dialog title={errorTitle} bind:open={saveErrorOpen} width="30rem">
  <p>{saveError}</p>
</Dialog>

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="34rem">
  <dl class="shortcuts">
    <dt><kbd>←</kbd> <kbd>→</kbd></dt><dd>Coup précédent, coup suivant</dd>
    <dt><kbd>↑</kbd> <kbd>↓</kbd> · <kbd>Origine</kbd> <kbd>Fin</kbd></dt><dd>Début, fin de la ligne</dd>
    <dt><kbd>Maj</kbd>+<kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Variante précédente, suivante au même coup</dd>
    <dt>Molette</dt><dd>Sur l'échiquier : avancer ou reculer d'un coup</dd>
    <dt>Menu des variantes</dt><dd>Molette ou <kbd>↑</kbd> <kbd>↓</kbd> pour choisir, <kbd>Entrée</kbd> ou <kbd>→</kbd> pour jouer, <kbd>Échap</kbd> ou <kbd>←</kbd> pour fermer</dd>
    <dt>Clic, glisser</dt><dd>Jouer un coup (absent de la partie : variante provisoire)</dd>
    <dt>Clic sur une case d'arrivée</dt><dd>Joue le coup si une seule pièce peut y aller ; sinon glisser vers la pièce qui s'y rend (ou la cliquer)</dd>
    <dt>Clic droit</dt><dd>Reprendre le coup ; glisser : flèche ; <kbd>Ctrl</kbd>+clic droit : cercle</dd>
    <dt>Clic droit sur un coup</dt><dd>Menu de la notation : signes, commentaire, variantes (promouvoir, supprimer, replier), nettoyage. Aussi <kbd>Menu</kbd> ou <kbd>Maj</kbd>+<kbd>F10</kbd></dd>
    <dt>Triangle au début d'une variante</dt><dd>Replier la variante (seul son premier coup reste) ou la déplier</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>A</kbd></dt><dd>Commentaire après le coup affiché</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>A</kbd></dt><dd>Commentaire avant le coup affiché</dd>
    <dt><kbd>F</kbd></dt><dd>Retourner l'échiquier</dd>
    <dt><kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>Partie précédente, suivante de la base</dd>
    <dt><kbd>Alt</kbd>+<kbd>F2</kbd></dt><dd>Lancer l'analyse du moteur (zone Moteur ouverte au besoin), ou l'arrêter ; aussi l'interrupteur en haut à droite de la zone</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>S</kbd></dt><dd>Enregistrer la partie dans sa base (partie hors base : choisir la base)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>S</kbd></dt><dd>Enregistrer sous : ajouter la partie à une base choisie ou nouvelle</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>H</kbd></dt><dd>En-tête de la partie (joueurs, tournoi, date, résultat…)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>E</kbd></dt><dd>Saisir une position</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie (autre fenêtre)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>C</kbd></dt><dd>Copier la partie (PGN, avec variantes et commentaires)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>V</kbd></dt><dd>Ouvrir ici la partie du presse-papiers (PGN copié d'un site, de ChessBase, ou partie copiée d'une liste)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd></dt><dd>Copier la position (FEN)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>W</kbd></dt><dd>Fermer la fenêtre</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Tab</kbd> · <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>Tab</kbd></dt><dd>Fenêtre suivante, précédente du programme</dd>
  </dl>
</Dialog>

<style>
  .zones-body {
    position: relative;
    flex-direction: column;
  }
  .top {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .bottom {
    flex: none;
    min-height: 0;
    border-top: 1px solid var(--border);
  }
  .board {
    flex: none;
    min-width: 0;
  }
  .board.alone {
    flex: 1;
  }
  .side {
    flex: 1 1 0;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .side.right {
    border-left: 1px solid var(--border);
  }
  .side.left {
    border-right: 1px solid var(--border);
  }
  .strip {
    position: absolute;
    z-index: 30;
    display: grid;
    place-items: center;
    border: 2px dashed var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: var(--text-sm);
    opacity: 0.92;
  }
  .strip.left {
    top: var(--space-2);
    left: var(--space-2);
    bottom: var(--space-2);
    width: 120px;
  }
  .strip.right {
    top: var(--space-2);
    right: var(--space-2);
    bottom: var(--space-2);
    width: 120px;
  }
  .strip.bottom {
    right: var(--space-2);
    bottom: var(--space-2);
    left: var(--space-2);
    height: 64px;
  }
  .strip.on {
    border-color: var(--accent);
    background: var(--accent-subtle);
    color: var(--text-primary);
  }
  .ghost {
    position: fixed;
    z-index: 100;
    padding: var(--space-0-5) var(--space-2);
    border: 1px solid var(--accent);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
    color: var(--text-primary);
    font-size: var(--text-xs);
    pointer-events: none;
  }
  .missing {
    margin: var(--space-3);
    font-size: var(--text-sm);
  }
  .missing p {
    margin: 0 0 var(--space-2);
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
  .muted {
    color: var(--text-muted);
  }
</style>
