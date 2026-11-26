---
name: chess-db-workflow
description: "Comment l'utilisateur fait avancer Chess DB — étapes numérotées, commit à sa demande, réponses en français"
metadata:
  node_type: memory
  type: feedback
  originSessionId: cd7723c7-1d84-4c35-b759-b4f2588711fb
  modified: 2026-11-22T10:13:44.614Z
---

L'utilisateur avance étape par étape (« Passons à l'étape N ») puis demande lui-même le commit (« Validez les modifications… »). Messages de commit en français, titre « Étape N : … ». Tout l'échange est en français.

Il lance `src-tauri/target/debug/chess-db.exe`, qui dépend du serveur Vite (port 1420) : penser à le lui rappeler, et ne pas confondre les maquettes de la page /design (ex. barre « Import de twic.pgn 62 % ») avec l'état réel.

Il ne connaît pas le jargon git (« poussé » l'a dérouté). Le dépôt n'a aucun dépôt distant (pas de GitHub) : ne plus écrire « rien n'a été poussé » ; dire simplement « commit enregistré » et expliquer les termes git en mots simples si besoin.

**Why:** il s'est cru bloqué sur un faux import, et a été dérouté par une « étape 9 » inexistante.
**How to apply:** coller à la numérotation du plan, signaler clairement ce qui est maquette ou fictif. Voir [[chess-db-roadmap]].
