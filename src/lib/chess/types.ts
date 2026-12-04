// Types des données renvoyées par les commandes Tauri (voir src-tauri/src/commands.rs).

/** Cadence de jeu d'une partie (longue = `classical`, aussi quand elle est inconnue). */
export type Cadence = "classical" | "rapid" | "blitz";

export type GameHeader = {
  id: number;
  white: string;
  black: string;
  whiteElo: number;
  blackElo: number;
  event: string;
  site: string;
  date: string;
  round: string;
  result: string;
  /** Code ECO du tag, sinon déduit des coups (`ecoDeduced`) ; vide si inconnu. */
  eco: string;
  ecoDeduced: boolean;
  /**
   * Ouverture reconnue par position (classification lichess) : toujours le nom anglais
   * d'origine ; traduite à l'affichage par `openingName()` (i18n/openings.svelte.ts). Vide sinon.
   */
  opening: string;
  plycount: number;
  hasError: boolean;
  /** Colonne VCS : symboles (1), variantes (2), commentaires (4). */
  annotations: number;
  /** Cadence, lue dans le tag TimeControl ; longue si inconnue. */
  cadence: Cadence;
  /** Partie supprimée : barrée dans la liste, retirée au compactage. */
  deleted?: boolean;
};

/** Partie enregistrée : son numéro dans la base et son en-tête relu. */
export type SavedGame = { id: number; header: GameHeader };

/** Nœud de l'arbre des coups. Le nœud 0 est la position de départ (sans coup). */
export type MoveNode = {
  parent: number | null;
  /** Suites : la première continue la ligne, les suivantes sont des variantes. */
  children: number[];
  /** Notation algébrique anglaise : `Nf3`, `O-O+`, `e8=Q#`, `--` (coup nul). */
  san: string;
  /** Départ + arrivée (`e2e4`, `e7e8q`) ; roque noté roi → case finale (`e1g1`). */
  uci: string;
  /** Position après le coup. */
  fen: string;
  /** Numéro du coup (`12` pour `12. Nf3` comme pour `12... Nf6`). */
  number: number;
  /** Coup joué par les Blancs. */
  white: boolean;
  nags?: number[];
  /** Commentaires avant le coup (début de variante). */
  commentsBefore?: string[];
  /** Commentaires après le coup ; sur le nœud 0, commentaire d'introduction. */
  commentsAfter?: string[];
  /** Coup joué sur l'échiquier, absent de la base (variante provisoire, non enregistrée). */
  provisional?: boolean;
};

export type Game = {
  header: GameHeader;
  /** Tag FEN du PGN, absent pour une partie depuis la position initiale. */
  fen: string | null;
  startFen: string;
  nodes: MoveNode[];
  /** Tags supplémentaires du PGN (Annotator, TimeControl…), dans leur ordre. */
  tags: [string, string][];
};

export type DatabaseInfo = {
  path: string;
  /** Nom affiché de la base. */
  name: string;
  games: number;
  players: number;
  events: number;
  /** Message de démarrage (base d'un ancien format mise de côté). */
  notice: string | null;
  /** L'index des positions (et les noms d'ouvertures) couvre toutes les parties. */
  positionIndex: boolean;
};

export type SortKey =
  | "id"
  | "white"
  | "black"
  | "whiteElo"
  | "blackElo"
  | "averageElo"
  | "result"
  | "event"
  | "date"
  | "eco"
  | "plycount"
  | "annotations";

export type Outcome = "win" | "loss" | "draw";
/** Résultat de la partie, sans joueur (recherche multi-critères). */
export type ResultFilter = "whiteWins" | "draw" | "blackWins" | "decisive";
/** À qui s'applique la fourchette d'Elo : les deux joueurs, au moins un, ou leur moyenne. */
export type EloMode = "both" | "either" | "average";
/** Sorte de nom proposé à l'autocomplétion. */
export type NameKind = "player" | "event" | "site";
export type NameSuggestion = { name: string; games: number };

/** Filtres (sous-chaînes, sans casse ni accents) et tri de la liste de parties. */
export type GameQuery = {
  /** Joueur, avec les Blancs ou les Noirs. */
  player?: string;
  white?: string;
  black?: string;
  event?: string;
  /** Parties d'un joueur précis (identifiant de la liste des joueurs). */
  playerId?: number | null;
  /** Parties d'un tournoi précis (identifiant de la fiche d'un joueur). */
  eventId?: number | null;
  /** Parties d'une édition précise d'un tournoi (onglet Tournois). */
  tournament?: TournamentKey | null;
  /** Parties annotées seulement (variantes, commentaires ou symboles). */
  annotated?: boolean;
  /** Ne pas montrer les parties supprimées (réglage de la fenêtre Base). */
  hideDeleted?: boolean;
  /** Résultat du point de vue du joueur cherché (`player` ou `playerId`) ; ignoré sans joueur. */
  outcome?: Outcome | null;
  /** Parties qui atteignent cette position (FEN), transpositions comprises. */
  position?: string | null;
  site?: string;
  /** `white` et `black` désignent les deux joueurs, quelle que soit leur couleur. */
  ignoreColors?: boolean;
  result?: ResultFilter | null;
  /** Cadences retenues ; vide ou les trois : pas de filtre. */
  cadences?: Cadence[];
  /** Masquer les parties qui répondent aux critères : la liste garde les autres (sans effet sans critère). */
  invert?: boolean;
  /** Dates AAAAMMJJ, bornes comprises (mois ou jour inconnu : 00) ; date inconnue exclue. */
  dateMin?: number | null;
  dateMax?: number | null;
  /** Fourchette d'Elo, bornes comprises ; Elo inconnu exclu. */
  eloMin?: number | null;
  eloMax?: number | null;
  eloMode?: EloMode;
  /** Codes ECO (1 = A00 … 500 = E99), bornes comprises ; tag, sinon code déduit. */
  ecoMin?: number | null;
  ecoMax?: number | null;
  /** Longueur en demi-coups, bornes comprises. */
  pliesMin?: number | null;
  pliesMax?: number | null;
  sort?: SortKey;
  descending?: boolean;
};

/** Score d'une liste de parties, du point de vue des Blancs. */
export type ResultScore = { whiteWins: number; draws: number; blackWins: number; unknown: number };

export type GamesPage = {
  total: number;
  offset: number;
  games: GameHeader[];
  /** Score des parties de la liste, quand elle est filtrée. */
  score: ResultScore | null;
};

/** Résultat de `search_position`. */
export type PositionSearch = {
  games: number;
  score: ResultScore;
  /** Profondeur de l'index (demi-coups) : une position atteinte plus tard n'est pas trouvée. */
  depth: number;
  elapsedMs: number;
};

/** Un coup de l'arbre d'ouvertures (commande `get_position_tree`). */
export type TreeMove = {
  /** Le coup, prêt à être joué sur l'échiquier. */
  move: LegalMove;
  games: number;
  score: ResultScore;
  /** Elo moyen du joueur qui joue le coup (0 si inconnu). */
  averageElo: number;
  ratedGames: number;
  /** Dernière année où le coup a été joué (0 si aucune date). */
  lastYear: number;
};

/** Un joueur des parties qui atteignent la position (zone Référence). */
export type NotablePlayer = {
  id: number;
  name: string;
  /** Elo le plus haut atteint dans ces parties. */
  elo: number;
  games: number;
  /** Points marqués (nulle : ½) sur les `scored` parties qui ont un résultat. */
  points: number;
  scored: number;
};

/** Arbre d'ouvertures d'une position. */
export type PositionTree = {
  /** Parties qui atteignent la position, transpositions comprises. */
  games: number;
  score: ResultScore;
  /** Coups suivants, du plus joué au moins joué. */
  moves: TreeMove[];
  /** Parties qui s'arrêtent dans cette position. */
  ended: number;
  players: NotablePlayer[];
  /** Profondeur de l'index (demi-coups) : une position atteinte plus tard n'est pas trouvée. */
  depth: number;
  elapsedMs: number;
};

/** Évènements `index-progress` (construction de l'index) et `verify-progress` (vérification). */
export type IndexProgress = { base: string; done: number; total: number; finished: boolean };

/**
 * Parties choisies dans une liste : lignes [début, fin[ de la liste filtrée et triée par
 * `query`, ou toute la liste (`ranges` nul). Le backend retrouve les parties lui-même.
 */
export type GameSelection = { query: GameQuery; ranges: [number, number][] | null };
/** Parties copiées : le presse-papiers de Windows a reçu leur PGN (`pgn`), sauf copie trop grande. */
export type CopyReport = { games: number; pgn: boolean };
/** Parties collées à la fin d'une base, à partir du numéro `firstId`. */
export type PasteReport = { games: number; firstId: number; gamesWithErrors: number; fromCopy: boolean };
/** Première partie du presse-papiers (fenêtre Partie) et nombre de parties qu'il contient. */
export type ClipboardGame = { game: Game; games: number };
export type ExportReport = { games: number; bytes: number; elapsedMs: number };

/** État de l'index des positions d'une base (fenêtre Maintenance). */
export type IndexStatus = {
  /** Les fichiers de l'index existent. */
  present: boolean;
  /** L'index couvre le contenu actuel de la base. */
  upToDate: boolean;
  /** Pourquoi il n'est pas à jour. */
  reason: string | null;
  /** Parties couvertes, profondeur (demi-coups), entrées, positions distinctes. */
  games: number;
  depth: number;
  entries: number;
  groups: number;
  /** Taille des fichiers de l'index, en octets. */
  size: number;
  /** Date de construction (ms depuis 1970). */
  builtAt: number | null;
};

/** Compte rendu de la vérification d'une base. */
/** Ce que le compactage retirerait : parties supprimées et place perdue (octets). */
export type CompactEstimate = { games: number; deleted: number; reclaimable: number; size: number };
/** Bilan d'un compactage (tailles du dossier de la base, en octets). */
export type CompactReport = {
  gamesBefore: number;
  gamesAfter: number;
  bytesBefore: number;
  bytesAfter: number;
  elapsedMs: number;
  indexMs: number;
};
/** En-tête d'une copie de sauvegarde (fichier .cdbak). */
export type BackupInfo = {
  name: string;
  games: number;
  /** Date de la copie, en millisecondes depuis 1970. */
  createdMs: number;
  format: string;
  files: { name: string; len: number }[];
  /** Taille du fichier, en octets. */
  size: number;
};
/**
 * Avancement d'un compactage, d'une copie de sauvegarde ou d'une restauration. `key` : la
 * base (pour une restauration, le fichier de sauvegarde). Étapes : `backup` (copie de
 * sauvegarde), `copy` (recopie des parties), `index` (index des positions), `restore`.
 */
export type MaintenanceProgress = {
  key: string;
  step: "backup" | "copy" | "index" | "restore" | "";
  done: number;
  total: number;
  finished: boolean;
};
/**
 * Parties d'une base renumérotées : `removed` = numéros retirés par un compactage
 * (intervalles [début, fin[ croissants), nul si la base a été remplacée (restauration).
 */
export type BaseRenumbered = { base: string; removed: [number, number][] | null };
/** Base renommée (`to` : nouveau dossier) ou supprimée (`to` nul). */
export type BaseMoved = { from: string; to: string | null };

export type VerifyReport = {
  games: number;
  gamesWithProblems: number;
  /** Premiers messages (« Partie 12 : coup illisible au demi-coup 37 »). */
  samples: string[];
  indexChecked: number;
  indexProblems: number;
  indexNote: string;
  elapsedMs: number;
};

/**
 * Recherche de doublons (fenêtre Base). `marked` : numéros des parties à marquer
 * (croissants) ; `keptSeveral` : groupes où plusieurs versions annotées différentes sont gardées.
 * Rien n'est modifié : le marquage se fait ensuite par `setGamesDeleted`.
 */
export type DuplicateScan = {
  games: number;
  groups: number;
  marked: number[];
  keptSeveral: number;
  elapsedMs: number;
};

// --- Joueurs (onglet Joueurs de la fenêtre Base) ---

export type PlayerSortKey = "name" | "games" | "maxElo" | "firstYear" | "lastYear";

/** Filtre (sous-chaîne du nom, sans casse ni accents) et tri de la liste des joueurs. */
export type PlayerQuery = { name?: string; sort?: PlayerSortKey; descending?: boolean };

export type PlayerRow = {
  id: number;
  name: string;
  games: number;
  /** 0 : aucun Elo connu. */
  maxElo: number;
  /** 0 : aucune partie datée. */
  firstYear: number;
  lastYear: number;
};

export type PlayersPage = { total: number; offset: number; players: PlayerRow[] };

/** Résultats du point de vue du joueur. */
export type Score = { wins: number; draws: number; losses: number; unknown: number };

export type PlayerEvent = {
  /** 0 : tournoi inconnu. */
  id: number;
  name: string;
  games: number;
  score: Score;
  /** `AAAA.MM.JJ`, `????.??.??` si inconnue. */
  firstDate: string;
  lastDate: string;
};

export type PlayerDetail = {
  player: PlayerRow;
  white: Score;
  black: Score;
  /** Du plus récent au plus ancien. */
  events: PlayerEvent[];
};

// --- Rapport sur un joueur (commande get_player_report, document écrit par $lib/report) ---

export type ReportOpening = {
  /** 1..=500 (filtre ecoMin / ecoMax). */
  eco: number;
  code: string;
  /** Nom lichess anglais de l'ouverture reconnue la plus fréquente ; vide sans index des positions. */
  name: string;
  /** Coups de cette ouverture, en SAN anglaise : « e4 e5 Nf3 Nc6 Bb5 ». */
  moves: string;
  games: number;
  score: Score;
};

export type ReportOpponent = {
  name: string;
  /** Elo le plus haut dans la base (0 : inconnu). */
  maxElo: number;
  games: number;
  rapid: number;
  blitz: number;
  score: Score;
};

export type ReportGame = {
  id: number;
  white: string;
  black: string;
  whiteElo: number;
  blackElo: number;
  /** `1-0`, `0-1`, `1/2-1/2`, `*`. */
  result: string;
  /** `AAAA.MM.JJ`, avec `?` pour l'inconnu. */
  date: string;
  event: string;
  eco: number;
  code: string;
  /** Nom lichess anglais (vide si aucune ouverture reconnue). */
  opening: string;
};

export type ColorReport = {
  games: number;
  score: Score;
  /** 0 : aucun Elo adverse connu. */
  averageOpponentElo: number;
  classical: number;
  rapid: number;
  blitz: number;
  openings: ReportOpening[];
  opponents: ReportOpponent[];
  strongest: ReportGame[];
};

export type PlayerProfile = {
  name: string;
  maxElo: number;
  firstYear: number;
  lastYear: number;
  white: ColorReport;
  black: ColorReport;
};

// --- Tournois (onglet Tournois de la fenêtre Base) ---

/**
 * Un tournoi : nom (identifiant) et édition. L'édition est l'année (`2023`, 0 si inconnue),
 * ou la date de la première partie (`20231228`) d'une édition à cheval sur deux années.
 */
export type TournamentKey = { event: number; edition: number };

export type TournamentSortKey = "name" | "year" | "site" | "games" | "averageElo";

/** Filtre (sous-chaîne du nom du tournoi ou du lieu) et tri de la liste des tournois. */
export type TournamentQuery = { name?: string; sort?: TournamentSortKey; descending?: boolean };

export type TournamentRow = {
  key: TournamentKey;
  name: string;
  /** « 2023 », « 2023/24 », vide si l'année est inconnue. */
  year: string;
  site: string;
  games: number;
  /** Moyenne des Elo connus (0 : aucun). */
  averageElo: number;
  /** `AAAA.MM.JJ`, `????.??.??` si inconnue. */
  firstDate: string;
  lastDate: string;
};

export type TournamentsPage = { total: number; offset: number; tournaments: TournamentRow[] };

/** Ce qu'on envoie dans la base temporaire « Presse-papiers ». */
export type ClipboardSource =
  | { kind: "tournament"; key: TournamentKey }
  | { kind: "tournamentOf"; game: number }
  | { kind: "player"; id: number }
  | { kind: "playerOf"; game: number; white: boolean };

export type ClipboardBaseReport = { path: string; name: string; games: number };

/** Évènement `import-progress` (toutes les 4096 parties et à la fin). */
export type ImportProgress = {
  games: number;
  gamesWithErrors: number;
  bytesRead: number;
  totalBytes: number;
  elapsedMs: number;
};

export type ImportReport = {
  games: number;
  plies: number;
  gamesWithErrors: number;
  /** Parties dont une variante contenait un coup illégal (fin de variante abandonnée). */
  gamesWithVariationErrors: number;
  /** Premières anomalies (numéro interne de la partie, à partir de 0). */
  errorSamples: { gameId: number; message: string }[];
  newPlayers: number;
  newEvents: number;
  newSites: number;
  bytesRead: number;
  elapsedMs: number;
  /** Erreur de lecture qui a arrêté l'import ; les parties précédentes sont conservées. */
  fatal: string | null;
};

/** Un coup légal et la position qu'il donne (commande `legal_moves`). */
export type LegalMove = {
  uci: string;
  san: string;
  from: string;
  to: string;
  /** Pièce de promotion (`q`, `r`, `b`, `n`). */
  promotion?: "q" | "r" | "b" | "n";
  fen: string;
};

/** Un coup classé par Heumas : score en centipions du point de vue du camp au trait (mat : ±(30000 − demi-coups)). */
export type HeumasMove = { uci: string; score: number };
/** Classement Heumas : du meilleur au moins bon ; depth = profondeur complète atteinte. */
export type HeumasRanking = { moves: HeumasMove[]; depth: number };

export type PositionMoves = {
  fen: string;
  moves: LegalMove[];
  /** Fin de partie atteinte : `mat`, `pat`, `matériel insuffisant`. */
  end?: string;
};

/** Position saisie, vérifiée et corrigée (commande `check_position`). */
export type CheckedPosition = { fen: string; warnings: string[] };

/** Une base de la bibliothèque (accueil). */
export type BaseSummary = {
  /** Dossier de la base : c'est aussi son identifiant. */
  path: string;
  name: string;
  games: number;
  /** Dans « Mes bases » ou ajoutée depuis un autre dossier. */
  location: "mine" | "added";
  /** Le dossier n'existe plus ou n'est plus une base. */
  missing: boolean;
};

export type LibraryView = {
  myBasesDir: string;
  /** « Mes bases » puis les bases ajoutées, par nom. */
  bases: BaseSummary[];
  /** Bases ouvertes récemment, la plus récente d'abord. */
  recent: BaseSummary[];
};

/** Paramètres d'une fenêtre de partie. */
export type GameWindowParams = { base: string | null; id: number | null; fen: string | null };

// --- Moteurs UCI ---

/** Un moteur de la liste de l'utilisateur. */
export type EngineConfig = {
  /** Vide pour un moteur ajouté : attribué à l'enregistrement. */
  id: string;
  name: string;
  /** Chemin du programme. */
  path: string;
  /** Valeurs choisies par l'utilisateur, par nom d'option (les autres : défaut du moteur). */
  options: Record<string, string>;
  /** Profil d'analyse proposé par défaut pour ce moteur ; absent : équilibré. */
  profile?: ReviewProfile;
};

/** Une option déclarée par le moteur. */
export type UciOption = {
  name: string;
  kind: "spin" | "check" | "combo" | "string" | "button";
  default: string | null;
  min: number | null;
  max: number | null;
  /** Valeurs possibles d'une option `combo`. */
  vars: string[];
};

/** Nom, auteur et options d'un moteur, lus en le lançant. */
export type EngineInfo = { name: string; author: string; options: UciOption[] };

/** Évaluation du point de vue des Blancs : centièmes de pion, ou mat en N (négatif : les Noirs matent). */
export type EngineScore = { cp?: number; mate?: number; bound?: "lower" | "upper" };

export type AnalysisLine = { multipv: number; depth: number; score: EngineScore; moves: LegalMove[] };

/** Analyse en cours d'une position. */
export type AnalysisEvent = {
  fen: string;
  /** Identifiant du moteur. */
  engine: string;
  depth: number;
  seldepth: number;
  nodes: number;
  nps: number;
  timeMs: number;
  lines: AnalysisLine[];
  /** Le moteur s'est arrêté ou ne répond pas. */
  error?: string;
  /** Position sans coup légal : rien à analyser. */
  end?: "mat" | "pat";
};

// --- Analyse de toute une partie (étape 25) ---

/** Jugement d'un coup par l'analyse : imprécision (?!), erreur (?), gaffe (??). */
export type Judgment = "inaccuracy" | "mistake" | "blunder";

/** Une position de la partie analysée, et le coup qui y mène (à partir de la position 1). */
export type PositionReview = {
  /** Évaluation du point de vue des Blancs. */
  cp?: number;
  mate?: number;
  /** Fin de partie sur l'échiquier. */
  end?: "mat" | "nulle";
  /** Chances de gain des Blancs, de −1 à 1 (courbe). */
  chances: number;
  depth: number;
  /** Meilleur coup du moteur dans cette position. */
  best?: LegalMove;
  judgment?: Judgment;
  /** Précision du coup qui mène ici (0 à 100). */
  accuracy?: number;
  /** Centièmes perdus par ce coup. */
  loss?: number;
  /** « Imprécision. Cc3 était meilleur. » */
  comment?: string;
  /** Meilleure ligne à la place du coup jugé. */
  line?: LegalMove[];
};

/** Bilan d'un joueur. */
export type PlayerReport = {
  inaccuracies: number;
  mistakes: number;
  blunders: number;
  /** Perte moyenne en centièmes. */
  acpl: number | null;
  /** Précision de la partie, puis de l'ouverture, du milieu de partie et de la finale. */
  accuracy: number | null;
  phases: (number | null)[];
};

export type Review = {
  positions: PositionReview[];
  /** Position où commence le milieu de partie, la finale. */
  middlegame: number | null;
  endgame: number | null;
  white: PlayerReport;
  black: PlayerReport;
};

/** Profil d'analyse : rapide, équilibré (comme lichess), profond. */
export type ReviewProfile = "fast" | "balanced" | "deep";

/** Réglages d'une analyse : `seconds` = 0 pour un profil (`profile`), sinon secondes par coup. */
export type ReviewSettings = { engine: string; seconds: number; threads: number; hash: number; profile: ReviewProfile };

/** Une analyse prête à afficher. */
export type ReviewView = {
  review: Review;
  /** Ligne principale analysée, en UCI. */
  moves: string[];
  engine: string;
  settings: ReviewSettings;
  /** Date de l'analyse, en secondes depuis 1970. */
  date: number;
  /** Les coups de la partie enregistrée ont changé depuis l'analyse. */
  stale: boolean;
  /** Analyse enregistrée dans la base. */
  saved: boolean;
};

/** Progression de l'analyse d'une partie (fenêtre Partie). */
export type GameReviewEvent = {
  done: number;
  total: number;
  elapsedMs: number;
  view?: ReviewView;
  finished: boolean;
  error?: string;
};

/** Parties à analyser dans une base, et celles dont l'analyse est à jour (sautées). */
export type ReviewEstimate = { games: number; plies: number; upToDate: number; upToDatePlies: number };

/** Progression de l'analyse d'une sélection ou d'une base (fenêtre Base). */
export type BaseReviewEvent = {
  done: number;
  total: number;
  pliesDone: number;
  plies: number;
  /** Parties non analysées (moteur en erreur, partie modifiée entre-temps). */
  failed: number;
  elapsedMs: number;
  finished: boolean;
  cancelled: boolean;
  error?: string;
};

/** Annotation d'un coup de la ligne principale, à ajouter à la partie. */
export type ReviewNote = { ply: number; nag: number; comment: string; line: string[] };

// --- Import depuis Internet (The Week in Chess, joueur Lichess ou Chess.com) ---

/** Étape d'un import en ligne. */
export type OnlineStage = "listing" | "downloading" | "waiting" | "importing" | "indexing";

/** Évènement `online-progress`. */
export type OnlineProgress = {
  base: string;
  stage: OnlineStage;
  /** Lot en cours (à partir de 1) et nombre de lots prévus (0 = inconnu). */
  current: number;
  total: number;
  /** Ce qui est téléchargé : « TWIC 1671 », « 2026-11 », pseudo Lichess. */
  label: string;
  /** Parties déjà importées. */
  games: number;
  bytes: number;
  bytesTotal: number | null;
  /** Attente demandée par le site (étape `waiting`). */
  waitSeconds: number;
};

/** Bilan d'un import en ligne ; arrêté en route, il garde les lots déjà importés. */
export type OnlineReport = {
  lots: number;
  games: number;
  gamesWithErrors: number;
  /** Parties déjà dans la base, laissées de côté. */
  skipped: number;
  cancelled: boolean;
  /** Erreur qui a arrêté l'import après au moins un lot. */
  error: string | null;
  elapsedMs: number;
};

export type TwicIssue = { number: number; date: string; games: number };

export type TwicInfo = {
  first: number;
  latest: number;
  /** Derniers numéros listés par le site, du plus récent au plus ancien (date AAAA-MM-JJ, vide si inconnue). */
  issues: TwicIssue[];
  lastImported: number | null;
};

export type TwicRange = { mode: "all" } | { mode: "from"; issue: number } | { mode: "next" } | { mode: "latest" };

export type OnlineSite = "lichess" | "chessCom";
export type Speed = "bullet" | "blitz" | "rapid" | "classical" | "correspondence";

export type PlayerPeriod = { mode: "all" } | { mode: "since"; date: string } | { mode: "next" };

export type PlayerImportOptions = {
  site: OnlineSite;
  username: string;
  period: PlayerPeriod;
  /** Cadences gardées ; vide = toutes. */
  speeds: Speed[];
  ratedOnly: boolean;
  clocks: boolean;
};

/** Fiche d'un joueur Lichess ou Chess.com. */
export type OnlinePlayerProfile = {
  site: OnlineSite;
  username: string;
  title: string | null;
  url: string;
  /** Inscription (ms depuis 1970). */
  created: number | null;
  closed: boolean;
  speeds: { speed: Speed; games: number; rating: number | null }[];
  /** Dernière partie déjà importée dans la base (ms). */
  lastImported: number | null;
};

// --- Fournisseurs d'IA (ai/mod.rs, ai/client.rs) ---

/** Famille de fournisseur (ProviderKind, sans renommage serde : majuscules). */
export type ProviderKind = "Anthropic" | "OpenAiCompatible" | "ClaudeCode";

export type ProviderConfig = {
  id: string;
  name: string;
  kind: ProviderKind;
  /** Identifiant du préréglage d'où vient le fournisseur (anthropic, openai…). */
  preset: string;
  baseUrl: string;
  model: string | null;
  active: boolean;
};

/** Un fournisseur et s'il a une clé (la clé ne sort jamais du Rust). */
export type ProviderView = { config: ProviderConfig; hasKey: boolean };

export type PriceSource = { kind: "provider" } | { kind: "table"; date: string } | { kind: "subscription" } | { kind: "unknown" };

export type ModelInfo = {
  id: string;
  displayName: string | null;
  contextTokens: number | null;
  maxOutputTokens: number | null;
  priceInPerMtok: number | null;
  priceOutPerMtok: number | null;
  priceSource: PriceSource;
};

export type ClaudeStatus = {
  found: string | null;
  version: string | null;
  loggedIn: boolean | null;
  detail: string | null;
};

/** Niveau de réflexion demandé à l'IA pour commenter une partie. */
export type AiLevel = "low" | "medium" | "high";

/** Fournisseur d'IA actif et s'il règle la réflexion (`ai_status`). */
export type AiStatus = { provider: string | null; supportsReasoning: boolean };

/** Coût prévu d'un commentaire de partie (`ai_estimate_game`). */
export type AiEstimate = {
  inputTokens: number;
  outputTokensExpected: number;
  outputTokensMax: number;
  /** Dollars pour la sortie attendue ; `null` sans prix connu ou avec un abonnement. */
  cost: number | null;
  /** Dollars pour la sortie maximale. */
  costMax: number | null;
  priceDate: string | null;
  /** Claude Code : abonnement, pas de coût au jeton. */
  subscription: boolean;
  model: string | null;
};

/** Coût prévu des commentaires de l'IA sur une sélection (`ai_estimate_base`) : totaux de toutes les requêtes. */
export type BaseAiEstimate = AiEstimate & {
  /** Parties choisies. */
  games: number;
  /** Parties qui seront commentées (une requête chacune). */
  requests: number;
};

/** Progression du lot de commentaires de l'IA (évènement `base-ai`). */
export type BaseAiEvent = {
  /** Parties traitées (commentées, sautées ou en échec), sur `total`. */
  done: number;
  total: number;
  /** Déjà commentées par l'IA. */
  skipped: number;
  failed: number;
  /** Textes écrits dans les parties. */
  written: number;
  /** Éléments refusés (commentaires, signes, variantes). */
  dropped: number;
  elapsedMs: number;
  finished: boolean;
  cancelled: boolean;
  /** Erreur qui a arrêté le lot. */
  stoppedBy?: "auth" | "rateLimit" | "notInstalled";
  error?: string;
};

/** Ce qui a été écrit dans la partie et ce qui a été écarté (`ai_comment_game`). */
export type AiApplied = {
  written: number;
  droppedComments: number;
  droppedTheory: number;
  droppedNags: number;
  droppedVariations: number;
  diagrams: number;
};

export type AiUsage = {
  model: string;
  inputTokens: number | null;
  outputTokens: number | null;
  thinkingTokens: number | null;
  ms: number;
  reasoningIgnored: boolean;
};

export type AiCommented = { game: Game; applied: AiApplied; usage: AiUsage };

export type AiReply = {
  json: unknown;
  text: string;
  model: string;
  inputTokens: number | null;
  outputTokens: number | null;
  ms: number;
};
