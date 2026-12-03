// Section du catalogue anglais : analyse de partie et de base (traduction de ../fr/review.ts).

import type { Translation } from "../types";
import type { review as fr } from "../fr/review";

export const review = {
  // --- Profils d'analyse (review.ts) ---
  "review.profile.fast": "Fast",
  "review.profile.balanced": "Balanced",
  "review.profile.balancedRecommended": "Balanced (recommended)",
  "review.profile.deep": "Deep",
  "review.help.fast":
    "Quick scan: finds the big errors (blunders) in a few seconds per game, but may miss finer mistakes. Ideal for sorting many games.",
  "review.help.balanced":
    "The right balance, comparable to lichess analysis: mistakes and inaccuracies are found reliably. Recommended.",
  "review.help.deep":
    "Very thorough analysis, about 10 times longer than Balanced: reserve it for your important games or complex positions. For a whole database, count hours, even days; the computer runs at full power the whole time.",

  // --- Durées, temps fixes, mémoire (review.ts) ---
  "review.unit.seconds": "{n} s",
  "review.unit.minutes": "{n} min",
  "review.unit.hours": "{n} h",
  "review.unit.hoursMinutes": "{h} h {min} min",
  "review.unit.days": "{n} d",
  "review.unit.daysHours": "{d} d {h} h",
  "review.quality.perMove": "{time} per move",
  "review.hash.mb": "{n} MB",
  "review.hash.gb": "{n} GB",

  // --- Fenêtre d'analyse (ReviewDialog) ---
  "review.dialog.titleGame": "Analyse game",
  "review.dialog.titleBase": "Analyse {what}",
  "review.dialog.start": "Start analysis",
  "review.dialog.startAnyway": "Start anyway",
  "review.dialog.noMove": "No move to analyse.",
  "review.engine.none": "No engine is installed. {add}",
  "review.engine.add": "Add an engine…",
  "review.field.engine": "Engine",
  "review.field.quality": "Quality",
  "review.quality.fixed": "Fixed time per move",
  "review.field.cores": "Cores",
  "review.field.workers": "Engines in parallel",
  "review.workers.option": "{n} (one core each)",
  "review.field.hash": "Memory (Hash)",
  "review.hash.total": "Total memory: {size}.",
  "review.hint.thinks": "The engine thinks for {time} on each position of the game.",
  "review.duration.estimate": "Estimated duration: {duration}.",
  "review.duration.positions": "Estimated duration: {duration} for {positions} positions.",
  "review.duration.games": {
    one: "Estimated duration: {duration} for {count} game.",
    other: "Estimated duration: {duration} for {count} games.",
  },
  "review.duration.long":
    "This is long: the computer will calculate for the whole time. You can stop the analysis at any time; the games already done stay saved, and a new analysis will pick up where it stopped.",
  "review.base.counting": "Counting games…",
  "review.base.estimate": "{games}.",
  "review.base.estimateSkipped": "{games}, of which {skipped}.",
  "review.base.skipped": { one: "{count} already analysed (skipped)", other: "{count} already analysed (skipped)" },
  "review.base.redo": "Also redo games already analysed",
  "review.base.annotateHint":
    "Each analysed game is replaced in the database by its annotated version: ?!, ? and ?? signs, the comment “Mistake. Nc3 was best.” and the engine line as a variation. Annotations already present are kept.",
  "review.base.allDone": "All these games are already analysed.",

  // --- Courbe sous l'échiquier (ReviewChart) ---
  "review.chart.section": "Game analysis",
  "review.chart.label": "Game evaluation chart",
  "review.chart.progress": "Analysis: {done} / {total} positions",
  "review.chart.progressLeft": "Analysis: {done} / {total} positions · about {left} left",
  "review.chart.summary": "{engine} · {quality}",
  "review.chart.summaryUnsaved": "{engine} · {quality} · unsaved",
  "review.chart.analyzedOn": "Analysed on {date}",
  "review.chart.stale": "outdated",
  "review.chart.staleTitle": "The moves of the game have changed since the analysis",
  "review.chart.annotate": "Add annotations",
  "review.chart.annotated": "Annotations added",
  "review.chart.annotateTitle":
    "?!, ? and ?? signs, comment and engine line as a variation, to be saved afterwards (Ctrl+S)",
  "review.chart.redo": "Redo…",
  "review.chart.hide": "Hide chart",
  "review.chart.hideTitle": "Hide the chart (Engines › Analyse game to show it again)",
  "review.chart.start": "Start",
  "review.chart.tip": "{move} · {evaluation}",
  "review.phase.middlegame": "Middlegame",
  "review.phase.endgame": "Endgame",

  // --- Bilan par joueur (ReviewSummary) ---
  "review.summary.label": "Analysis summary",
  "review.summary.inaccuracy": { one: "inaccuracy", other: "inaccuracies" },
  "review.summary.mistake": { one: "mistake", other: "mistakes" },
  "review.summary.blunder": { one: "blunder", other: "blunders" },
  "review.summary.nextTitle": "Jump to the next move of this kind",
  "review.summary.accuracyTitle": "Accuracy of the game",
  "review.summary.percent": "{n}%",
  "review.summary.acpl": "Avg. loss",
  "review.summary.acplTitle": "Average loss, in centipawns",
  "review.summary.phaseTitle": "Accuracy: {phase}",
  "review.phase.opening": "Opening",
  "review.phase.middle": "Middle",
  "review.ai.comment": "Add the AI's comments",
  "review.ai.noProvider": "No AI provider is active: pick one in Settings > Artificial intelligence.",
  "review.ai.level": "AI reasoning",
  "review.ai.low": "Low",
  "review.ai.medium": "Medium",
  "review.ai.high": "High",
  "review.ai.noReasoning": "This model does not let you adjust reasoning: the level has no effect.",
  "review.ai.estimating": "Estimating the cost…",
  "review.ai.estimateFailed": "Cannot estimate the cost.",
  "review.ai.tokens": "Estimate before the analysis: about {input} tokens sent, {output} received (at most {max}).",
  "review.ai.cost": "Estimated cost: {cost} (at most {max}), prices of {date}.",
  "review.ai.subscription": "Claude Code subscription: no per-token cost.",
  "review.ai.noPrice": "Model price unknown: cost not estimated.",
} as const satisfies Translation<typeof fr>;
