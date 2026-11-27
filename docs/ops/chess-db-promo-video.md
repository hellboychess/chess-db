# chess-db-promo-video

Pierre a fait réaliser une vidéo de présentation (43,6 s, FR et TR, avec/sans musique) en mode « création à deux » du plugin video-shotcraft, le 22–23 novembre 2026. Tout est dans `promo/` : `SPEC.md` (choix validés : style A « Salle d'analyse », 9 plans, musique Tech House calée au temps, écarts § 8), `video/` (projet Remotion ; rendus dans `video/out/final/`), `capture/tool.mjs` (pilote la version release via WebView2 `--remote-debugging-port=9222`, renomme « Mega Database 2026 » en « Base de maîtres » dans le DOM avant chaque capture).

**Why:** la vidéo sert à faire connaître le logiciel aux amis de Pierre (dossier Drive « partage »).

**How to apply:** pour la refaire après une évolution du logiciel, recapturer avec `capture/tool.mjs` (sans jamais écrire dans la base : l'analyse se lance sur une copie hors base), puis `npx remotion render src/index.ts ChessDbPromo|ChessDbPromoTR … [--props=props-nobgm.json]` dans `promo/video`. L'atelier workbench du plugin ne s'ouvre pas sur ce PC (liens symboliques Windows refusés). Voir [[chess-db-roadmap]], [[chess-db-workflow]].
