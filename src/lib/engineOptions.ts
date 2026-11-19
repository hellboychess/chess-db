// Explications des options UCI des moteurs (fenêtre Moteurs), pour quelqu'un qui n'y
// connaît rien : à quoi sert l'option, et quand la changer. Clé = nom de l'option en
// minuscules. Les options marquées `common` sont montrées d'emblée ; les autres sont
// rangées dans « Options avancées ».

export type OptionHelp = { text: string; common?: boolean };

const HELP: Record<string, OptionHelp> = {
  // --- Communes à la plupart des moteurs ---
  threads: {
    common: true,
    text:
      "Nombre de cœurs du processeur que le moteur utilise. Plus il y en a, plus il calcule vite. " +
      "Laissez-en un ou deux libres pour que l'ordinateur reste fluide. " +
      "Pour Lc0, qui calcule sur la carte graphique, 0 (automatique) ou 2 suffisent.",
  },
  hash: {
    common: true,
    text:
      "Mémoire (en Mo) où le moteur garde les positions déjà calculées pour ne pas les refaire. " +
      "Plus elle est grande, mieux il analyse longtemps une même position. " +
      "256 à 1024 Mo conviennent ; ne dépassez pas la moitié de la mémoire de l'ordinateur.",
  },
  "clear hash": { text: "Vide la mémoire des positions déjà calculées." },
  ponder: { text: "Réfléchir pendant le temps de l'adversaire (parties contre le moteur). Sans effet sur l'analyse." },
  multipv: { text: "Nombre de meilleurs coups montrés. Se règle dans la zone Moteur." },
  syzygypath: {
    common: true,
    text:
      "Dossier des tables de finales Syzygy (fichiers .rtbw et .rtbz), si vous les avez téléchargées. " +
      "Avec elles, le moteur connaît le résultat exact des finales de 7 pièces ou moins. " +
      "Laissez vide si vous ne les avez pas.",
  },
  syzygyprobedepth: {
    text: "Profondeur minimale à partir de laquelle les tables de finales sont consultées. Laissez la valeur par défaut.",
  },
  syzygy50moverule: {
    text: "Tenir compte de la règle des 50 coups dans les tables de finales. Laissez cochée pour des évaluations exactes.",
  },
  syzygyprobelimit: {
    text: "Nombre maximal de pièces pour consulter les tables de finales (7 = toutes les tables). Laissez la valeur par défaut.",
  },
  syzygyfastplay: { text: "Jouer vite dans les finales des tables (parties contre le moteur). Sans intérêt pour l'analyse." },
  uci_showwdl: {
    common: true,
    text: "Afficher aussi les chances de gain, de nulle et de perte (en %) en plus de l'évaluation en pions.",
  },
  uci_limitstrength: {
    common: true,
    text:
      "Affaiblir volontairement le moteur au niveau Elo choisi dans UCI_Elo (pour jouer contre lui). " +
      "À laisser décochée pour analyser : sinon, ses évaluations sont moins justes.",
  },
  uci_elo: {
    common: true,
    text: "Niveau Elo visé quand UCI_LimitStrength est cochée. Sans effet si UCI_LimitStrength est décochée.",
  },
  uci_chess960: { text: "Échecs aléatoires (Fischer 960)." },
  uci_analysemode: { text: "Mode analyse, toujours activé par le programme." },
  uci_opponent: { text: "Nom et niveau de l'adversaire, envoyés par certains logiciels de jeu. Sans effet sur l'analyse." },
  uci_ratingadv: { text: "Écart de niveau avec l'adversaire (parties contre le moteur). Sans effet sur l'analyse." },
  uci_showmovesleft: { text: "Afficher l'estimation du nombre de coups restant avant la fin de la partie." },

  // --- Stockfish ---
  "skill level": {
    common: true,
    text: "Force de jeu de 0 (très faible) à 20 (maximum). Laissez 20 pour analyser : en dessous, le moteur se trompe exprès.",
  },
  "move overhead": {
    text: "Marge de temps (en millisecondes) gardée à chaque coup en partie contre la montre. Sans effet sur l'analyse.",
  },
  nodestime: { text: "Compte le temps en nombre de positions plutôt qu'en secondes (tournois de moteurs). Laissez 0." },
  evalfile: {
    text: "Fichier du réseau d'évaluation (NNUE) livré avec Stockfish. Ne le changez que si vous savez ce que vous faites.",
  },
  evalfilesmall: { text: "Second fichier d'évaluation (NNUE) livré avec Stockfish. Laissez la valeur par défaut." },
  numapolicy: { text: "Répartition du calcul entre les processeurs des grosses machines. Laissez « auto »." },
  "debug log file": { text: "Fichier où le moteur écrit ses échanges, pour chercher une panne. Laissez vide." },
  "use nnue": { text: "Utiliser l'évaluation par réseau de neurones (bien plus forte). Laissez activé." },
  contempt: {
    text: "Pousse le moteur à éviter (valeur positive) ou rechercher les nulles. Pour une analyse objective, laissez la valeur par défaut.",
  },

  // --- Lc0 (Leela) ---
  weightsfile: {
    common: true,
    text:
      "Fichier du réseau de neurones (.pb.gz) : c'est le « cerveau » de Lc0, et il fait l'essentiel de sa force. " +
      "<autodiscover> prend le réseau rangé à côté du programme.",
  },
  backend: {
    common: true,
    text:
      "Ce qui fait les calculs du réseau : la carte graphique (cuda, cuda-fp16, dx12, opencl…) ou le processeur (blas, eigen…). " +
      "Laissez la valeur par défaut, choisie pour votre version de Lc0.",
  },
  backendoptions: { text: "Réglages avancés du calcul sur la carte graphique. Laissez vide." },
  minibatchsize: {
    text: "Nombre de positions envoyées ensemble à la carte graphique. 0 = automatique. Laissez la valeur par défaut.",
  },
  nncachesize: {
    common: true,
    text: "Nombre d'évaluations du réseau gardées en mémoire pour ne pas les refaire. Plus grand = un peu plus rapide, plus de mémoire.",
  },
  ramlimitmb: { text: "Mémoire maximale (en Mo) que Lc0 peut utiliser ; 0 = sans limite." },
  scoretype: {
    text: "Façon d'afficher l'évaluation. Laissez la valeur par défaut : le programme la convertit en pions.",
  },
  contemptmode: {
    text: "À qui s'applique le « contempt » (refus de la nulle). Pour une analyse objective, laissez la valeur par défaut.",
  },
  wdlcalibrationelo: {
    text: "Niveau des joueurs supposé pour calculer les chances de gain et de nulle. 0 = niveau du moteur. Laissez la valeur par défaut.",
  },
  drawscore: { text: "Valeur donnée à une nulle (0 = une demi-victoire). Laissez 0 pour une analyse objective." },
  logfile: { text: "Fichier où Lc0 écrit ses échanges, pour chercher une panne. Laissez vide." },
  configfile: { text: "Fichier de réglages lu au démarrage de Lc0. Laissez la valeur par défaut." },
  nodespersecondlimit: { text: "Limite la vitesse de calcul (0 = sans limite). Laissez 0." },
  movesleftmaxeffect: { text: "Réglage fin de la recherche de Lc0. Laissez la valeur par défaut." },
  twofolddraws: { text: "Considérer une position répétée deux fois comme nulle dans les calculs. Laissez cochée." },
  verbosemovestats: { text: "Afficher des statistiques détaillées sur chaque coup. Inutile ici." },
  timemanager: { text: "Gestion du temps en partie contre la montre. Sans effet sur l'analyse." },
  moveoverheadms: { text: "Marge de temps (en millisecondes) en partie contre la montre. Sans effet sur l'analyse." },
};

/** Explication pour les options que ce fichier ne connaît pas. */
const UNKNOWN =
  "Réglage propre à ce moteur. Si vous ne savez pas à quoi il sert, laissez la valeur par défaut : " +
  "elle est choisie par les auteurs du moteur pour bien fonctionner.";

/** Explication d'une option (texte de l'infobulle). */
export function optionHelp(name: string): string {
  const h = HELP[name.toLowerCase()];
  return h?.text || UNKNOWN;
}

/** Option utile à la plupart des gens (montrée d'emblée) ; sinon rangée dans « Options avancées ». */
export function isCommonOption(name: string): boolean {
  return !!HELP[name.toLowerCase()]?.common;
}
