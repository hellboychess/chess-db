---
name: chess-db-installer-drive
description: "À chaque reconstruction de l'installateur Chess DB : mettre à jour changelog + fiche des fonctionnalités (fr et tr), envoyer setup + 4 Google Docs dans le dossier Google Drive « partage » en remplaçant les anciens"
metadata:
  node_type: memory
  type: feedback
  originSessionId: fd680507-2fe3-4a5d-a80f-7caec41b6b96
  modified: 2026-11-22T09:59:42.164Z
---

Demande de Pierre (22 novembre 2026) : à CHAQUE reconstruction de l'installateur (`npx tauri build` → `src-tauri/target/release/bundle/nsis/Chess DB_0.1.0_x64-setup.exe`), le copier dans son Google Drive, dossier « partage » (id `1FozT5XAuT1-u83m0i4iTBmvvE1RrFYPg`, partagé par lien avec ses amis), en remplaçant le setup précédent, avec un changelog récapitulatif.

**Why:** il distribue le programme à des amis (dont un ami turc) par ce dossier ; ils doivent toujours y trouver la dernière version et ce qui a changé.

**How to apply:**
1. Mettre à jour les 4 documents de la racine du dépôt, pour des utilisateurs, chaque promesse vérifiée dans le code, puis les commiter : `CHANGELOG.md` (nouveautés, plus récent en haut, entrées datées), `FONCTIONNALITES.md` (fiche de toutes les fonctionnalités, à compléter quand une fonction arrive), et leurs versions turques `CHANGELOG.tr.md` / `FONCTIONNALITES.tr.md` pour l'ami turc de Pierre (demande du 22 novembre ; traduction par sous-agent haiku avec les termes EXACTS du catalogue src/lib/i18n/tr, relue par Opus : en turc, les noms d'ouvertures restent en anglais ; commentaire d'analyse « Hata. En iyi hamle Nc3 idi. »).
2. Pas de Google Drive pour ordinateur sur ce PC : passer par le connecteur Google Drive. `create_file` avec `base64Content` = référence `sha256:<hash>:C:/chess-db/...` (setup : `contentMimeType` application/x-msdownload, `disableConversionToGoogleType` true ; documents : text/markdown SANS désactiver la conversion → Google Docs avec titres et listes : « Chess DB - Nouveautés », « Chess DB - Fonctionnalités », « Chess DB - Yenilikler (Türkçe) », « Chess DB - Özellikler (Türkçe) »).
3. Le connecteur ne remplace pas le contenu d'un fichier : envoyer le nouveau d'abord, puis `trash_file` sur l'ancien setup et les anciennes versions des 4 Google Docs (corbeille, récupérable 30 jours), puis lister le dossier pour vérifier.
4. Chaque envoi crée un nouvel identifiant : un lien direct vers l'ancien fichier ne marche plus, le lien du dossier oui.

Voir aussi [[chess-db-workflow]], [[chess-db-roadmap]].
