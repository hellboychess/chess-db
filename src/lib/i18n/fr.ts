// Catalogue de référence : les textes de l'interface, en français.
//
// Règles :
// - Une clé par texte, préfixée par la fenêtre ou le composant (« settings. »…) ;
//   « common. » pour les mots partagés (Annuler, Fermer…).
// - Paramètres entre accolades : « {name} ». Un nombre passé en paramètre est
//   écrit selon la langue (1 234 en français, 1,234 en anglais).
// - Pluriel : un objet { one, other } (et zero, two, few, many si la langue en a
//   besoin), choisi d'après le paramètre `count` avec Intl.PluralRules. En
//   français, « one » vaut pour 0 et 1.
// - Les autres catalogues (en.ts…) doivent avoir exactement ces clés : svelte-check
//   signale toute clé manquante ou en trop.
//
// Exemples d'emploi : voir src/lib/i18n/index.svelte.ts et SettingsDialog.svelte.

export const fr = {
  // --- Paramètres ---
  "settings.title": "Paramètres",
  "settings.language": "Langue",
  "settings.language.auto": "Automatique (langue de Windows)",
  "settings.theme": "Thème de l'interface",
  "settings.theme.dark": "Sombre",
  "settings.theme.light": "Clair",
  "settings.board": "Échiquier",
  "settings.board.pieces": "Figurines",
  "settings.board.squares": "Cases",
  "settings.board.squareColors": "Couleurs des cases",
  "settings.board.color.brown": "Bois",
  "settings.board.color.blue": "Bleu",
  "settings.board.color.green": "Vert",
  "settings.board.color.grey": "Gris",
  "settings.board.coordinates": "Coordonnées sur les bords",
  "settings.board.rightClickUndo": "Clic droit pour reprendre le coup (sinon : cercle, comme sur lichess)",
  "settings.board.glyphs": "Signes d'appréciation du coup sur l'échiquier (!!, !, !?, ?!, ?, ?? en couleur, comme lichess)",
  "settings.board.autoQueen": "Promotion automatique en dame (sinon : choix de la pièce)",
  "settings.board.bestArrow": "Flèche du meilleur coup (moteur en marche, coups jugés par l'analyse)",
  "settings.board.speed": "Glissement",
  "settings.speed.instant": "Instantané",
  "settings.speed.fast": "Rapide",
  "settings.speed.normal": "Normal",
  "settings.speed.slowish": "Assez lent",
  "settings.speed.slow": "Lent",
  "settings.board.preview": "Aperçu",
  "settings.notation": "Notation (fenêtre Partie)",
  "settings.notation.columns": "En colonnes",
  "settings.notation.inline": "En ligne",
  "settings.notation.font": "Police",
  "settings.notation.fontHint": "Figurines et signes de la notation",
  "settings.notation.unicode": "Standard (Unicode)",
  "settings.notation.sample": "Aperçu :",
  "settings.notation.cbMissing":
    "La police {font} n'est pas installée sur cet ordinateur : les figurines standard sont employées. Installez-la (elle est fournie avec ChessBase), puis rouvrez la fenêtre.",
  "settings.sound": "Son",
  "settings.sound.enabled": "Son à chaque coup",
  "settings.sound.volume": "Volume",
  "settings.sound.move": "Coup",
  "settings.sound.capture": "Prise",
  "settings.sound.builtIn": "Intégré (bois)",
  "settings.sound.builtInTitle": "Son intégré",
  "settings.sound.try": "Essayer",
  "settings.sound.choose": "Choisir…",
  "settings.sound.useBuiltIn": "Son intégré",
  "settings.navigation": "Navigation",
  "settings.navigation.variationMenu": "Choisir la variante en avançant (molette, →)",
  "settings.list": "Liste des parties",
  "settings.list.compact": "Compacte",
  "settings.list.comfortable": "Aérée",
  "settings.bases": "Bases",
  "settings.bases.autoIndex": "Construire l'index des positions automatiquement",
  "settings.bases.exportEvals": "Export PGN : évaluations des parties analysées ([%eval], lu par lichess)",
  "settings.bases.reference": "Base de référence",
  "settings.bases.referenceGame": "Base de la partie affichée",
  "settings.bases.hint":
    "À l'ouverture d'une base et après chaque import. L'index sert à la recherche de position et aux noms d'ouvertures ; il occupe environ 400 Mo par million de parties. Désactivé, il se construit à la première recherche de position ou depuis Fichier › Maintenance de la base. La base de référence alimente l'arbre d'ouvertures et la zone Référence de la fenêtre Partie.",
  "settings.boardSizeHint": "La taille de l'échiquier se règle en déplaçant les séparateurs entre les panneaux.",
  "settings.defaults": "Valeurs par défaut",

  // --- Sons (sélecteur de fichier) ---
  "sound.pickTitle": "Choisir le son « {name} »",
  "sound.filterSounds": "Sons",
  "sound.filterAll": "Tous les fichiers",
} as const;
