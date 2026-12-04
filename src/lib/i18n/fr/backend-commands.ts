// Section du catalogue français : messages du Rust (commands), voir fr/backend.ts et ../README.md.

import type { Section } from "../types";

export const backend_commands = {
  "backend.cmd.importBusy":
    "Un import est en cours dans cette base, réessayez quand il sera terminé.",
  "backend.cmd.indexMissing":
    "L'index des positions de cette base n'est pas encore construit.",
  "backend.cmd.nothingToPaste":
    "Le presse-papiers ne contient pas de partie (copiez une partie ou un texte PGN).",
  "backend.cmd.baseBusy":
    "La base est occupée par un autre travail ; réessayez dans un instant.",
  "backend.cmd.oldFormat":
    "Cette base était dans un ancien format (version {version}). Elle a été mise de côté dans « {path} » ; réimportez vos fichiers PGN pour retrouver vos parties avec leurs commentaires et variantes.",
  "backend.cmd.baseNotFound": "La base « {path} » est introuvable.",
  "backend.cmd.openFailed": "Impossible d'ouvrir « {path} » : {error}",
  "backend.cmd.libraryWriteFailed":
    "Impossible d'enregistrer la liste des bases : {error}",
  "backend.cmd.windowClosed": "Cette fenêtre a été fermée.",
  "backend.cmd.importInterrupted": "Tâche d'import interrompue : {error}",
  "backend.cmd.invalidPosition": "Position invalide : {error}",
  "backend.cmd.saveFailed": "Enregistrement impossible : {error}",
  "backend.cmd.gameNotFoundAfterSave":
    "Partie {game} introuvable après l'enregistrement.",
  "backend.cmd.saveInterrupted": "Enregistrement interrompu : {error}",
  "backend.cmd.deleteFailed": "Suppression impossible : {error}",
  "backend.cmd.deleteInterrupted": "Suppression interrompue : {error}",
  "backend.cmd.clipboardWriteFailed":
    "Impossible d'écrire dans le presse-papiers : {error}",
  "backend.cmd.clipboardUnavailable": "Presse-papiers inaccessible : {error}",
  "backend.cmd.clipboardReadFailed":
    "Impossible de lire le presse-papiers : {error}",
  "backend.cmd.gameError": "Partie {game} : {error}",
  "backend.cmd.noGamesToCopy": "Aucune partie à copier.",
  "backend.cmd.copyInterrupted": "Copie interrompue : {error}",
  "backend.cmd.pgnUnreadable": "PGN illisible : {error}",
  "backend.cmd.pasteFailed": "Collage impossible : {error}",
  "backend.cmd.copiedReadFailed":
    "Lecture des parties copiées impossible : {error}",
  "backend.cmd.pasteInterrupted": "Collage interrompu : {error}",
  "backend.cmd.writeFailed": "Écriture de « {path} » impossible : {error}",
  "backend.cmd.exportInterrupted": "Export interrompu : {error}",
  "backend.cmd.fileWriteFailed": "Impossible d'écrire « {path} » : {error}",
  "backend.cmd.readFailed": "Impossible de lire « {path} » : {error}",
  "backend.cmd.readInterrupted": "Lecture interrompue : {error}",
  "backend.cmd.soundTooBig":
    "« {path} » est trop gros pour un son de coup (5 Mo au plus).",
  "backend.cmd.playerNotFound": "Joueur introuvable (n° {id}).",
  "backend.cmd.clipboardCreateFailed":
    "Presse-papiers impossible à créer : {error}",
  "backend.cmd.gamesReadFailed": "Lecture des parties impossible : {error}",
  "backend.cmd.clipboardCopyFailed":
    "Copie dans le presse-papiers impossible : {error}",
  "backend.cmd.playerNoName": "Ce joueur n'a pas de nom.",
  "backend.cmd.gameNoTournament": "Cette partie n'a pas de nom de tournoi.",
  "backend.cmd.gameNotFound": "Partie introuvable.",
  "backend.cmd.noGamesToSend":
    "Aucune partie à envoyer dans le presse-papiers.",
  "backend.cmd.clipboardPlaceFailed":
    "Presse-papiers impossible à mettre en place : {error}",
  "backend.cmd.clipboardInterrupted": "Presse-papiers interrompu : {error}",
  "backend.cmd.indexBuildFailed":
    "Construction de l'index des positions impossible : {error}",
  "backend.cmd.indexBuildInterrupted":
    "Construction de l'index interrompue : {error}",
  "backend.cmd.indexDeleteFailed": "Impossible de supprimer l'index : {error}",
  "backend.cmd.verifyFailed": "Vérification impossible : {error}",
  "backend.cmd.verifyInterrupted": "Vérification interrompue : {error}",
  "backend.cmd.searchInterrupted": "Recherche interrompue : {error}",
  "backend.cmd.treeInterrupted": "Calcul de l'arbre interrompu : {error}",
  "backend.cmd.replaceFailed":
    "Impossible de mettre en place la nouvelle version de la base : {error}",
  "backend.cmd.backupFailed": "Copie de sauvegarde impossible : {error}",
  "backend.cmd.computeInterrupted": "Calcul interrompu : {error}",
  "backend.cmd.compactFailed": "Compactage impossible : {error}",
  "backend.cmd.compactInterrupted": "Compactage interrompu : {error}",
  "backend.cmd.backupInterrupted": "Copie de sauvegarde interrompue : {error}",
  "backend.cmd.fileError": "« {path} » : {error}",
  "backend.cmd.restoreFailed": "Restauration impossible : {error}",
  "backend.cmd.restoreInterrupted": "Restauration interrompue : {error}",
  "backend.cmd.baseWindowOpen":
    "La fenêtre de la base « {name} » est ouverte : fermez-la d'abord.",
  "backend.cmd.nameTaken":
    "Une base ou un dossier « {name} » existe déjà à cet endroit.",
  "backend.cmd.renameFailed":
    "Impossible de renommer le dossier « {path} » : {error}",
  "backend.cmd.renamedNameNotSaved":
    "Dossier renommé, mais nom non enregistré : {error}",
  "backend.cmd.renameInterrupted": "Renommage interrompu : {error}",
  "backend.cmd.engineReadInterrupted":
    "Lecture du moteur interrompue : {error}",
  "backend.cmd.engineStartInterrupted":
    "Lancement du moteur interrompu : {error}",
  "backend.cmd.engineStopInterrupted": "Arrêt du moteur interrompu : {error}",
  "backend.cmd.startPositionUnreadable":
    "Position de départ illisible : {error}",
  "backend.cmd.analysisSaveFailed":
    "Enregistrement de l'analyse impossible : {error}",
  "backend.cmd.analysisSaveInterrupted":
    "Enregistrement de l'analyse interrompu : {error}",
  "backend.cmd.analysisDeleteFailed":
    "Suppression de l'analyse impossible : {error}",
  "backend.cmd.analysisDeleteInterrupted":
    "Suppression de l'analyse interrompue : {error}",
  "backend.cmd.analysisReadInterrupted":
    "Lecture de l'analyse interrompue : {error}",
  "backend.cmd.oneGameExpected": "Une partie attendue.",
  "backend.cmd.gameUnreadable": "Partie illisible : {error}",
  "backend.cmd.estimateInterrupted": "Estimation interrompue : {error}",
  "backend.cmd.gameChanged": "La partie a été modifiée pendant le commentaire.",
  "backend.cmd.prepInterrupted": "Préparation interrompue : {error}",
  "backend.cmd.linkInvalid": "Lien non reconnu : {url}",
  "backend.cmd.linkGameNotFound": "La partie n° {id} n'existe pas dans « {path} ».",
  "backend.cmd.reportBadName": "Nom de rapport invalide.",
  "backend.cmd.reportWriteFailed": "Impossible d'écrire le rapport « {path} » : {error}",
  "backend.cmd.reportOpenFailed": "Le rapport « {path} » est enregistré, mais le navigateur n'a pas pu l'ouvrir : {error}",
  "backend.cmd.onlineBusy":
    "Un import depuis Internet est déjà en cours dans cette base.",
  "backend.cmd.onlineCancelled": "Import annulé.",
  "backend.cmd.onlineNotFound": "Rien à l'adresse {url} (page introuvable).",
  "backend.cmd.onlineTooManyRequests":
    "Le site refuse encore la demande après plusieurs minutes d'attente ({url}). Réessayez plus tard.",
  "backend.cmd.onlineStatus": "Le site a répondu par une erreur {status} ({url}).",
  "backend.cmd.onlineTooLarge": "Réponse trop grande ({url}).",
  "backend.cmd.onlineNetwork":
    "Impossible de joindre le site ({url}) : {error}",
  "backend.cmd.twicNothingImported":
    "Aucun numéro de The Week in Chess n'a encore été importé dans cette base.",
  "backend.cmd.twicNoPgn": "Le numéro {issue} de The Week in Chess ne contient pas de fichier PGN.",
  "backend.cmd.twicBadZip": "Le numéro {issue} de The Week in Chess est illisible : {error}",
  "backend.cmd.onlinePlayerInvalidName":
    "« {name} » n'est pas un pseudo valide (lettres, chiffres, _ et - seulement).",
  "backend.cmd.onlinePlayerNotFound": "Le joueur « {name} » est introuvable sur ce site.",
  "backend.cmd.onlinePlayerNothingImported":
    "Aucune partie de « {name} » n'a encore été importée dans cette base.",
  "backend.cmd.onlinePlayerBadDate": "Date invalide : « {date} ».",
  "backend.cmd.onlinePlayerBadResponse": "Réponse du site illisible : {error}",
  "backend.cmd.printOpenFailed": "Impossible d'ouvrir le PDF « {path} » : {error}",
  "backend.cmd.printWriteFailed": "Impossible d'écrire le PDF « {path} » : {error}",
  "backend.cmd.printNoGames": "Aucune partie à imprimer",
  "backend.cmd.printNotAvailable": "L'impression PDF n'est pas encore disponible",
} as const satisfies Section<"backend.cmd">;
