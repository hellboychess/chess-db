// Section du catalogue français : import depuis Internet (The Week in Chess, joueur
// Lichess ou Chess.com), voir ../README.md.

import type { Section } from "../types";

export const online = {
  "online.title": "Importer depuis Internet",
  "online.titleNamed": "Importer depuis Internet dans « {name} »",
  "online.tabs": "Source",
  "online.tab.twic": "The Week in Chess",
  "online.tab.lichess": "Lichess",
  "online.tab.chessCom": "Chess.com",
  "online.import": "Importer",
  "online.loading": "Interrogation du site…",
  "online.retry": "Réessayer",

  // --- The Week in Chess ---
  "online.twic.intro":
    "Les parties des tournois de la semaine, un numéro chaque lundi depuis 2012 (n° 920).",
  "online.twic.latest": "Dernier numéro paru : n° {issue} du {date}.",
  "online.twic.latestNoDate": "Dernier numéro paru : n° {issue}.",
  "online.twic.inBase": "Dans cette base : jusqu'au n° {issue}.",
  "online.twic.notInBase": "Aucun numéro de TWIC n'a encore été importé dans cette base.",
  "online.twic.next": "Les nouveaux numéros depuis le dernier import",
  "online.twic.nextRange": "n° {from} à {to}",
  "online.twic.issue": "n° {issue}",
  "online.twic.upToDate": "la base est à jour",
  "online.twic.nextNone": "aucun numéro importé pour l'instant",
  "online.twic.latestOnly": "Seulement le dernier numéro",
  "online.twic.fromIssue": "À partir du numéro",
  "online.twic.fromDate": "À partir du",
  "online.twic.dateIssue": "n° {issue}, paru le {date}",
  "online.twic.dateIssueAbout": "n° {issue}, paru vers le {date}",
  "online.twic.all": "Tout depuis le début",
  "online.twic.allHint": "n° {first} à {latest}",
  "online.twic.summary": {
    one: "{count} numéro à télécharger (n° {from}), quelques secondes.",
    other: "{count} numéros à télécharger (n° {from} à {to}), environ {time}.",
  },
  "online.twic.nothing": "Rien à télécharger.",
  "online.twic.overlap":
    "Les numéros {from} à {to} sont déjà dans cette base : leurs parties seront en double.",

  // --- Joueur Lichess ou Chess.com ---
  "online.player.username": "Pseudo",
  "online.player.placeholder": "ex. {example}",
  "online.player.search": "Rechercher",
  "online.player.searchFirst": "Cherchez d'abord le joueur.",
  "online.player.joined": "Inscrit le {date}",
  "online.player.closed": "Compte fermé",
  "online.player.page": "Voir sa page",
  "online.player.speed": "Cadence",
  "online.player.games": "Parties",
  "online.player.rating": "Classement",
  "online.player.inBase": "Dans cette base : ses parties jusqu'au {date}.",
  "online.player.notInBase": "Aucune partie de ce joueur n'a encore été importée dans cette base.",
  "online.player.period": "Parties",
  "online.player.next": "Les nouvelles parties depuis le dernier import",
  "online.player.all": "Toutes ses parties",
  "online.player.since": "Depuis le",
  "online.player.speeds": "Cadences",
  "online.player.ratedOnly": "Parties classées seulement",
  "online.player.clocks": "Garder le temps à la pendule de chaque coup",
  "online.player.variants": "Les variantes (Chess960…) ne sont jamais importées.",
  "online.player.duplicates": "Les parties déjà dans la base sont laissées de côté.",
  "online.player.lichessTime":
    "Environ {count} parties : Lichess en envoie une vingtaine par seconde, comptez {time}.",
  "online.player.chessComTime": "Chess.com envoie les parties mois par mois.",
  "online.player.chessComClassical": "Sur Chess.com : parties « rapid » de 25 minutes et plus.",

  "online.speed.bullet": "Bullet",
  "online.speed.blitz": "Blitz",
  "online.speed.rapid": "Rapide",
  "online.speed.classical": "Longue",
  "online.speed.correspondence": "Par correspondance",

  // --- Import en cours ---
  "online.running.title": "Import depuis Internet",
  "online.running.into": "Dans « {name} »",
  "online.stage.listing": "Recherche de ce qu'il y a à télécharger…",
  "online.stage.downloading": "Téléchargement de {label}…",
  "online.stage.downloadingBytes": "Téléchargement de {label} : {size}",
  "online.stage.waiting": "Le site demande de patienter : nouvelle tentative dans {seconds} s.",
  "online.stage.importing": "Import de {label}…",
  "online.stage.indexing": "Index des positions des nouvelles parties…",
  "online.stage.indexingPercent": "Index des positions des nouvelles parties : {percent} %",
  "online.running.step": "{current} sur {total}",
  "online.running.games": "Parties importées",
  "online.running.elapsed": "Temps écoulé",
  "online.running.browse":
    "Vous pouvez masquer cette fenêtre et consulter la base pendant ce temps : la barre d'état suit l'import.",
  "online.hide": "Masquer",
  "online.cancel": "Arrêter",
  "online.cancelling": "Arrêt en cours…",
  "online.status": "Import depuis Internet : {label}",
  "online.status.step": "Import depuis Internet : {label} ({current} sur {total})",

  // --- Bilan ---
  "online.done.finished": "Import terminé",
  "online.done.cancelled": "Import arrêté",
  "online.done.interrupted": "Import interrompu",
  "online.done.none": "Aucune partie importée.",
  "online.done.games": {
    one: "{count} partie importée en {time}.",
    other: "{count} parties importées en {time}.",
  },
  "online.done.upToDate": "Rien de nouveau : la base est à jour.",
  "online.done.skipped": {
    one: "{count} partie déjà dans la base a été laissée de côté.",
    other: "{count} parties déjà dans la base ont été laissées de côté.",
  },
  "online.done.errors": {
    one: "{count} partie contient un coup illégal : elle s'arrête avant.",
    other: "{count} parties contiennent un coup illégal : elles s'arrêtent avant.",
  },
  "online.done.resume":
    "Les parties déjà importées restent dans la base. Pour reprendre, relancez l'import « depuis le dernier import ».",
  "online.done.again": "Autre import",
  "online.failed": "Import impossible",
  "online.failed.notModified": "La base n'a pas été modifiée.",
  "online.back": "Retour",
} as const satisfies Section<"online">;
