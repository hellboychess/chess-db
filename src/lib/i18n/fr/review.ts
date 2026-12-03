// Section du catalogue français : analyse de partie et de base (voir ../README.md).

import type { Section } from "../types";

export const review = {
  // --- Profils d'analyse (review.ts) ---
  "review.profile.fast": "Rapide",
  "review.profile.balanced": "Équilibrée",
  "review.profile.balancedRecommended": "Équilibrée (recommandée)",
  "review.profile.deep": "Profonde",
  "review.help.fast":
    "Survol rapide : repère les grosses fautes (gaffes) en quelques secondes par partie, mais peut laisser passer des erreurs plus fines. Idéal pour trier beaucoup de parties.",
  "review.help.balanced":
    "Le bon compromis, comparable à l'analyse de lichess : les erreurs et imprécisions sont trouvées de façon fiable. Recommandé.",
  "review.help.deep":
    "Analyse très poussée, environ 10 fois plus longue qu'Équilibrée : à réserver à vos parties importantes ou aux positions complexes. Sur une base entière, comptez des heures, voire des jours ; l'ordinateur calcule à plein pendant tout ce temps.",

  // --- Durées, temps fixes, mémoire (review.ts) ---
  "review.unit.seconds": "{n} s",
  "review.unit.minutes": "{n} min",
  "review.unit.hours": "{n} h",
  "review.unit.hoursMinutes": "{h} h {min} min",
  "review.unit.days": "{n} j",
  "review.unit.daysHours": "{d} j {h} h",
  "review.quality.perMove": "{time} par coup",
  "review.hash.mb": "{n} Mo",
  "review.hash.gb": "{n} Go",

  // --- Fenêtre d'analyse (ReviewDialog) ---
  "review.dialog.titleGame": "Analyser la partie",
  "review.dialog.titleBase": "Analyser {what}",
  "review.dialog.start": "Lancer l'analyse",
  "review.dialog.startAnyway": "Lancer quand même",
  "review.dialog.noMove": "Aucun coup à analyser.",
  "review.engine.none": "Aucun moteur n'est installé. {add}",
  "review.engine.add": "Ajouter un moteur…",
  "review.field.engine": "Moteur",
  "review.field.quality": "Qualité",
  "review.quality.fixed": "Temps fixe par coup",
  "review.field.cores": "Cœurs",
  "review.field.workers": "Moteurs en parallèle",
  "review.workers.option": "{n} (un cœur chacun)",
  "review.field.hash": "Mémoire (Hash)",
  "review.hash.total": "Mémoire totale : {size}.",
  "review.hint.thinks": "Le moteur réfléchit {time} sur chaque position de la partie.",
  "review.duration.estimate": "Durée estimée : {duration}.",
  "review.duration.positions": "Durée estimée : {duration} pour {positions} positions.",
  "review.duration.games": {
    one: "Durée estimée : {duration} pour {count} partie.",
    other: "Durée estimée : {duration} pour {count} parties.",
  },
  "review.duration.long":
    "C'est long : l'ordinateur calculera pendant tout ce temps. Vous pourrez arrêter l'analyse à tout moment ; les parties déjà faites restent enregistrées, et une nouvelle analyse reprendra là où elle s'est arrêtée.",
  "review.base.counting": "Calcul du nombre de parties…",
  "review.base.estimate": "{games}.",
  "review.base.estimateSkipped": "{games}, dont {skipped}.",
  "review.base.skipped": { one: "{count} déjà analysée (sautée)", other: "{count} déjà analysées (sautées)" },
  "review.base.redo": "Refaire aussi les parties déjà analysées",
  "review.base.annotateHint":
    "Chaque partie analysée est remplacée dans la base par sa version annotée : signes ?!, ? et ??, commentaire « Erreur. Cc3 était meilleur. » et ligne du moteur en variante. Les annotations déjà présentes sont gardées.",
  "review.base.allDone": "Toutes ces parties sont déjà analysées.",

  // --- Courbe sous l'échiquier (ReviewChart) ---
  "review.chart.section": "Analyse de la partie",
  "review.chart.label": "Courbe d'évaluation de la partie",
  "review.chart.progress": "Analyse : {done} / {total} positions",
  "review.chart.progressLeft": "Analyse : {done} / {total} positions · reste environ {left}",
  "review.chart.summary": "{engine} · {quality}",
  "review.chart.summaryUnsaved": "{engine} · {quality} · non enregistrée",
  "review.chart.analyzedOn": "Analysée le {date}",
  "review.chart.stale": "ancienne",
  "review.chart.staleTitle": "Les coups de la partie ont changé depuis l'analyse",
  "review.chart.annotate": "Ajouter les annotations",
  "review.chart.annotated": "Annotations ajoutées",
  "review.chart.annotateTitle":
    "Signes ?!, ? et ??, commentaire et ligne du moteur en variante, à enregistrer ensuite (Ctrl+S)",
  "review.chart.redo": "Refaire…",
  "review.chart.hide": "Masquer la courbe",
  "review.chart.hideTitle": "Masquer la courbe (Moteurs › Analyser la partie pour la revoir)",
  "review.chart.start": "Départ",
  "review.chart.tip": "{move} · {evaluation}",
  "review.phase.middlegame": "Milieu de partie",
  "review.phase.endgame": "Finale",

  // --- Bilan par joueur (ReviewSummary) ---
  "review.summary.label": "Bilan de l'analyse",
  "review.summary.inaccuracy": { one: "imprécision", other: "imprécisions" },
  "review.summary.mistake": { one: "erreur", other: "erreurs" },
  "review.summary.blunder": { one: "gaffe", other: "gaffes" },
  "review.summary.nextTitle": "Aller au coup suivant de cette sorte",
  "review.summary.accuracyTitle": "Précision de la partie",
  "review.summary.percent": "{n} %",
  "review.summary.acpl": "Perte moy.",
  "review.summary.acplTitle": "Perte moyenne, en centièmes de pion",
  "review.summary.phaseTitle": "Précision : {phase}",
  "review.phase.opening": "Ouverture",
  "review.phase.middle": "Milieu",
  "review.ai.comment": "Ajouter les commentaires de l'IA",
  "review.ai.noProvider": "Aucun fournisseur d'IA n'est actif : choisissez-en un dans Paramètres > Intelligence artificielle.",
  "review.ai.level": "Réflexion de l'IA",
  "review.ai.low": "Faible",
  "review.ai.medium": "Moyen",
  "review.ai.high": "Élevé",
  "review.ai.noReasoning": "Ce modèle ne permet pas de régler la réflexion : le niveau n'a pas d'effet.",
  "review.ai.estimating": "Estimation du coût…",
  "review.ai.estimateFailed": "Estimation du coût impossible.",
  "review.ai.tokens": "Estimation avant l'analyse : environ {input} jetons envoyés, {output} reçus (au plus {max}).",
  "review.ai.cost": "Coût estimé : {cost} (au plus {max}), prix du {date}.",
  "review.ai.subscription": "Abonnement Claude Code : pas de coût au jeton.",
  "review.ai.noPrice": "Prix du modèle inconnu : coût non estimé.",
} as const satisfies Section<"review">;
