---
name: chess-db-captures
description: Comment capturer la version installée de Chess DB (WebView2 piloté par CDP) et où sont les captures (dépôt + Drive)
metadata:
  node_type: memory
  type: reference
  originSessionId: efe9062a-ee95-4536-a47e-0780f1c02de1
  modified: 2026-11-22T22:28:47.438Z
---

Captures faites le 22 novembre 2026 : 25 PNG + 2 vidéos MP4 dans `C:\chess-db\captures` (non commité) et dans le Drive, dossier « Chess DB - Captures d'écran » (id `1Woz_nGn7_xYcZuGhAyO0HzS5OvV9FapH`) à l'intérieur de « partage ».

Méthode qui marche (pas d'outil computer-use sur ce PC) : lancer `%LOCALAPPDATA%\Chess DB\chess-db.exe` avec la variable `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` (l'app doit être fermée avant), puis piloter chaque fenêtre (Accueil `/`, Base `/base`, Partie `/game`) par CDP depuis Node 24 (WebSocket intégré) : Page.captureScreenshot, Input.dispatchMouseEvent/KeyEvent, Page.startScreencast + ffmpeg pour les vidéos (injecter un faux curseur, sinon la souris est invisible).

**Précautions :** sauvegarder puis restaurer `%APPDATA%\com.chessdb.app\windows.json` (le redimensionnement change les tailles mémorisées) ; remettre langue/thème ; fermer les parties avec « Ne pas enregistrer » ; l'analyse complète d'une partie d'une base s'enregistre automatiquement dans la base, donc la faire sur une copie collée hors base (Ctrl+C puis Ctrl+V dans une nouvelle partie).

Voir [[chess-db-installer-drive]], [[chess-db-workflow]].
