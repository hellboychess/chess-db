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
};

export type GameMove = {
  /** Notation algébrique anglaise : `Nf3`, `O-O+`, `e8=Q#`. */
  san: string;
  /** Départ + arrivée (`e2e4`, `e7e8q`) ; roque noté roi → case finale (`e1g1`). */
  uci: string;
  /** Position après le coup. */
  fen: string;
};

export type Game = {
  header: GameHeader;
  /** Tag FEN du PGN, absent pour une partie depuis la position initiale. */
  fen: string | null;
  startFen: string;
  moves: GameMove[];
};
