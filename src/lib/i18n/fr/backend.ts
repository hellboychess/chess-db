// Section du catalogue français : messages envoyés par le Rust (clé + paramètres,
// voir src-tauri/src/i18n.rs, macro msg!). Un paramètre `error` contient souvent le
// message du système (langue de Windows) ou un autre message du Rust, traduit lui aussi.

import type { Section } from "../types";

export const backend = {
  // --- Fichiers ---
  "backend.io.createDir": "Impossible de créer « {path} » : {error}",

  // --- Moteurs (engine.rs) ---
  "backend.engine.notFound": "Programme du moteur introuvable : {path}",
  "backend.engine.launchFailed": "Impossible de lancer le moteur : {error}",
  "backend.engine.noStdin": "Entrée du moteur indisponible",
  "backend.engine.noStdout": "Sortie du moteur indisponible",
  "backend.engine.notUci": "Ce programme ne répond pas comme un moteur UCI.",
  "backend.engine.noAnswer": "Le moteur ne répond pas : {error}",
  "backend.engine.stopped": "Le moteur s'est arrêté.",
  "backend.engine.noProgram": "Un moteur n'a pas de programme.",
  "backend.engine.unknown": "Ce moteur n'est plus dans la liste des moteurs.",
  "backend.engine.badPosition": "Position illisible : {error}",

  // --- Fournisseurs d'IA (ai/mod.rs) ---
  "backend.ai.saveFailed": "Impossible d'enregistrer la liste des fournisseurs d'IA : {error}",
  "backend.ai.keyStore": "Gestionnaire d'identifiants indisponible : {error}",
  "backend.ai.unknown": "Ce fournisseur n'est plus dans la liste des fournisseurs d'IA.",
  "backend.ai.noActive": "Aucun fournisseur d'IA n'est actif : choisissez-en un dans Paramètres > Intelligence artificielle.",
  "backend.ai.emptyKey": "La clé d'API est vide.",
  "backend.ai.timeout": "Le fournisseur n'a pas répondu à temps.",
  "backend.ai.connect": "Impossible de joindre le fournisseur : {error}",
  "backend.ai.auth": "Clé refusée par le fournisseur (code {status}) : {detail}",
  "backend.ai.noModel": "Modèle introuvable chez le fournisseur : {detail}",
  "backend.ai.rateLimit": "Trop de requêtes ou quota atteint : {detail}",
  "backend.ai.httpError": "Erreur du fournisseur (code {status}) : {detail}",
  "backend.ai.badReply": "Réponse illisible, ce n'est pas du JSON : {text}",
  "backend.ai.truncated": "Réponse coupée à la limite de jetons (niveau de réflexion : {level}) ; choisissez un niveau plus bas.",
  "backend.ai.truncatedPlain": "Réponse coupée à la limite de jetons.",
  "backend.ai.claudeNotInstalled": "Claude Code n'est pas installé sur cet ordinateur.",
  "backend.ai.claudeLoggedOut": "Claude Code n'est pas connecté : lancez `claude` dans un terminal puis /login.",
  "backend.ai.claudeUnknown": "Impossible de savoir si Claude Code est connecté.",
  "backend.ai.claudeError": "Claude Code a renvoyé une erreur : {detail}",
  "backend.ai.claudeExit": "Claude Code s'est arrêté (code {code}) : {detail}",
  "backend.ai.noModelChosen": "Aucun modèle n'est choisi pour ce fournisseur.",
  "backend.ai.noBaseUrl": "L'adresse du fournisseur est vide.",

  // --- Bibliothèque des bases (library.rs) ---
  "backend.library.nameEmpty": "Donnez un nom à la base.",
  "backend.library.nameTooLong": "Le nom est trop long ({max} caractères au plus).",
  "backend.library.nameChar": "Le caractère « {char} » n'est pas permis dans un nom de base.",
  "backend.library.nameDot": "Le nom ne peut pas finir par un point.",
  "backend.library.trashCancelled": "Suppression annulée.",
  "backend.library.trashFailed": "Impossible de mettre « {path} » dans la corbeille (code {code}).",
  "backend.library.noTrash": "La corbeille n'est pas disponible ici : supprimez « {path} » à la main.",
  "backend.library.exists": "Une base ou un dossier « {name} » existe déjà dans Mes bases.",
  "backend.library.notBase": "« {path} » n'est pas une base Chess DB (fichier meta.sqlite introuvable).",

  // --- Position saisie (position.rs) ---
  "backend.position.badFen": "FEN illisible : {error}",
  "backend.position.impossible": "Position impossible.",
  "backend.position.refused": "Position impossible : {reasons}.",
  "backend.position.emptyBoard": "l'échiquier est vide",
  "backend.position.missingKing": "il manque un roi",
  "backend.position.tooManyKings": "un camp a plusieurs rois",
  "backend.position.pawnsOnBackRank": "un pion est sur la première ou la dernière rangée",
  "backend.position.oppositeCheck": "le camp qui n'a pas le trait est en échec",
  "backend.position.impossibleCheck": "l'échec est impossible à obtenir",
  "backend.position.tooMuchMaterial": "un camp a trop de pièces",
  "backend.position.castlingRemoved": "Droits de roque impossibles retirés.",
  "backend.position.epRemoved": "Case de prise en passant impossible retirée.",

  // --- Analyse de partie (review.rs) ---
  "backend.review.cancelled": "Analyse arrêtée.",
  "backend.review.unreadableMove": "coup illisible au demi-coup {ply}",
  "backend.review.badNullMove": "coup nul impossible au demi-coup {ply}",
  "backend.review.illegalMove": "coup illégal au demi-coup {ply} : {uci}",
  "backend.review.engineTimeout": "Le moteur {name} ne répond pas.",
  "backend.review.engineStopped": "Le moteur {name} s'est arrêté.",
} as const satisfies Section<"backend">;
