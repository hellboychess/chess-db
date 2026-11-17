// Types des données renvoyées par les commandes Tauri (voir src-tauri/src/commands.rs).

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
  eco: string;
  plycount: number;
  hasError: boolean;
  /** Colonne VCS : symboles (1), variantes (2), commentaires (4). */
  annotations: number;
};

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
};

export type SortKey =
  | "id"
  | "white"
  | "black"
  | "whiteElo"
  | "blackElo"
  | "result"
  | "event"
  | "date"
  | "eco"
  | "plycount"
  | "annotations";

export type Outcome = "win" | "loss" | "draw";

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
  /** Parties annotées seulement (variantes, commentaires ou symboles). */
  annotated?: boolean;
  /** Résultat du point de vue du joueur cherché (`player` ou `playerId`) ; ignoré sans joueur. */
  outcome?: Outcome | null;
  sort?: SortKey;
  descending?: boolean;
};

export type GamesPage = { total: number; offset: number; games: GameHeader[] };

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
