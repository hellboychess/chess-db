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
} as const satisfies Section<"backend">;
