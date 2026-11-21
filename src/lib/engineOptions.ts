// Explications des options UCI des moteurs (fenêtre Moteurs), pour quelqu'un qui n'y
// connaît rien : à quoi sert l'option, et quand la changer. Clé = nom de l'option en
// minuscules. Les options marquées `common` sont montrées d'emblée ; les autres sont
// rangées dans « Options avancées ». Le nom des options (Hash, Threads…) est envoyé
// au moteur : il n'est jamais traduit. Seules les explications le sont (clés de
// traduction, à afficher avec t()).

import type { PlainKey } from "$lib/i18n/index.svelte";

export type OptionHelp = { text: PlainKey; common?: boolean };

const HELP: Record<string, OptionHelp> = {
  // --- Communes à la plupart des moteurs ---
  threads: { common: true, text: "engine.opt.threads" },
  hash: { common: true, text: "engine.opt.hash" },
  "clear hash": { text: "engine.opt.clearHash" },
  ponder: { text: "engine.opt.ponder" },
  multipv: { text: "engine.opt.multipv" },
  syzygypath: { common: true, text: "engine.opt.syzygyPath" },
  syzygyprobedepth: { text: "engine.opt.syzygyProbeDepth" },
  syzygy50moverule: { text: "engine.opt.syzygy50MoveRule" },
  syzygyprobelimit: { text: "engine.opt.syzygyProbeLimit" },
  syzygyfastplay: { text: "engine.opt.syzygyFastPlay" },
  uci_showwdl: { common: true, text: "engine.opt.uciShowWdl" },
  uci_limitstrength: { common: true, text: "engine.opt.uciLimitStrength" },
  uci_elo: { common: true, text: "engine.opt.uciElo" },
  uci_chess960: { text: "engine.opt.uciChess960" },
  uci_analysemode: { text: "engine.opt.uciAnalyseMode" },
  uci_opponent: { text: "engine.opt.uciOpponent" },
  uci_ratingadv: { text: "engine.opt.uciRatingAdv" },
  uci_showmovesleft: { text: "engine.opt.uciShowMovesLeft" },

  // --- Stockfish ---
  "skill level": { common: true, text: "engine.opt.skillLevel" },
  "move overhead": { text: "engine.opt.moveOverhead" },
  nodestime: { text: "engine.opt.nodesTime" },
  evalfile: { text: "engine.opt.evalFile" },
  evalfilesmall: { text: "engine.opt.evalFileSmall" },
  numapolicy: { text: "engine.opt.numaPolicy" },
  "debug log file": { text: "engine.opt.debugLogFile" },
  "use nnue": { text: "engine.opt.useNnue" },
  contempt: { text: "engine.opt.contempt" },

  // --- Lc0 (Leela) ---
  weightsfile: { common: true, text: "engine.opt.weightsFile" },
  backend: { common: true, text: "engine.opt.backend" },
  backendoptions: { text: "engine.opt.backendOptions" },
  minibatchsize: { text: "engine.opt.miniBatchSize" },
  nncachesize: { common: true, text: "engine.opt.nnCacheSize" },
  ramlimitmb: { text: "engine.opt.ramLimitMb" },
  scoretype: { text: "engine.opt.scoreType" },
  contemptmode: { text: "engine.opt.contemptMode" },
  wdlcalibrationelo: { text: "engine.opt.wdlCalibrationElo" },
  drawscore: { text: "engine.opt.drawScore" },
  logfile: { text: "engine.opt.logFile" },
  configfile: { text: "engine.opt.configFile" },
  nodespersecondlimit: { text: "engine.opt.nodesPerSecondLimit" },
  movesleftmaxeffect: { text: "engine.opt.movesLeftMaxEffect" },
  twofolddraws: { text: "engine.opt.twoFoldDraws" },
  verbosemovestats: { text: "engine.opt.verboseMoveStats" },
  timemanager: { text: "engine.opt.timeManager" },
  moveoverheadms: { text: "engine.opt.moveOverheadMs" },
};

/** Explication pour les options que ce fichier ne connaît pas. */
const UNKNOWN: PlainKey = "engine.opt.unknown";

/** Clé de traduction de l'explication d'une option (à passer à t()). */
export function optionHelp(name: string): PlainKey {
  return HELP[name.toLowerCase()]?.text ?? UNKNOWN;
}

/** Option utile à la plupart des gens (montrée d'emblée) ; sinon rangée dans « Options avancées ». */
export function isCommonOption(name: string): boolean {
  return !!HELP[name.toLowerCase()]?.common;
}
