# INBOX

<!-- The developer writes here whenever they want; nobody asks them to. Freeform bullets.
     The loop consumes it at every task boundary (the mod), with `tools/status.py inbox-consume`,
     which prints the contents, archives them to discussions/inbox-<ts>.md and empties
     this file. Items that change the plan become plan_edit.py edits with a Changes line;
     items that change a standing fact go to HOW_WE_WORK.md.
     Routing: each bullet becomes an I<n> row in discussions/INDEX.md, deferred:<P> or now.
     First match wins: `-> 3.12` / `-> Gen 4`; `Gen N` beyond this generation; a later
     plan phase id (`3.11 ...`); the word `later` (next open phase); else now. The current
     or an earlier phase, or an id not in GENERATION_PLAN.md, routes now. -->

- 2026-12-03 Pierre, retour sur le livre imprimé (« très classe, correspond bien à ce que je souhaitais »), à traiter :
- En-tête joueur : Elo, s'il est présent, après le nom entre parenthèses : `Debailleul, P (1970)`.
- Prénom réduit à l'initiale, pour gagner de la place.
- Nom de l'ouverture en texte avant le code ECO.
- Textes et coups de la partie justifiés, pas alignés à gauche.
- Analyse d'une partie : un bouton qui ajoute l'évaluation du coup en commentaire texte ; voire poser automatiquement un signe (+=, ±, etc.) selon l'évaluation, avec une table de correspondance à définir.
- Variantes : certaines lignes de coups ne commencent pas sur l'indentation gauche (espace en tête de ligne, ex. ` 30.♘e3 ♖f4`), et un retour à la ligne tombe entre le numéro et le coup (`22.` / `♘xd6`, `29.` / `♔f1`) : numéro et coup doivent rester insécables.
