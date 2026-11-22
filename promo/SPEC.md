# Chess DB : vidéo de présentation — spécification

Mode : **création à deux** (video-shotcraft, guided-free-creation). Ce fichier garde ce
que Pierre a validé ; il sert de référence pour la fabrication et pour la relecture finale.

## 1. Résumé du produit — validé le 22 novembre 2026

| Point | Décision |
|---|---|
| Produit | Logiciel Windows de bases de parties d'échecs, rapide même avec des millions de parties, avec moteur pour étudier |
| Public | Joueurs de club et joueurs sérieux (garder ses parties, préparer un adversaire, analyser) |
| Usage | Présentation d'environ 40 s pour donner envie d'installer ; posée avec le setup dans le dossier Drive « partage », envoyée aux amis |
| Points forts | Vitesse sur des millions de parties ; Heumas + analyse assistée ; analyse de toute une partie avec bilan ; import direct depuis Internet |
| Fonctions montrées (5) | 1. liste de millions de parties, lignes colorées par cadence · 2. recherche (joueur, puis position) · 3. import Lichess / Chess.com / TWIC · 4. Heumas et analyse assistée · 5. analyse de partie (courbe, précision, erreurs). Fin : français / anglais / turc, thème clair et sombre |
| Phrase d'ouverture | « Des millions de parties. Une seule fenêtre pour les comprendre. » |
| Format | ~40 s, 1920×1080, 30 i/s ; **deux versions de langue (français, turc)** depuis le même montage (seuls les textes changent) |
| Son | Pas de voix. Musique rythmée de la bibliothèque, coupes calées sur le rythme, bruitages (pièce posée, prise, clics). Livré aussi en version sans musique (bruitages seuls) |
| Données | Vraies parties publiques de grands maîtres, capturées dans le vrai logiciel avec la base de Pierre. « Mega Database 2026 » renommée en nom neutre à la capture. Ni ChessBase ni lichess cités dans la vidéo |

## 2. Repères visuels relevés dans le logiciel (`src/app.css`)

- Surfaces : app `#141517`, panneau `#1c1d20`, élevé `#25272b`, sélection `#213550`
- Texte : `#e7e5e1` / `#b3b0a9` / `#96938b` ; accent `#6aa5e6` (plein `#2d6ab0`)
- Cadences : rapide `#4fb7a0`, blitz `#e5964a`
- Échiquier : clair `#ecdab9`, foncé `#ae8a68` ; dernier coup `rgb(178 200 64 / .48)`
- Signes : !! `#3fc9a8` · ! `#72c46f` · !? `#e27fd8` · ?! `#6fb8ea` · ? `#e8a53c` · ?? `#f27a72`
- Police : Inter Variable (400/500/600/700) ; chiffres en Cascadia Mono ; figurines FigurineCB AriesSP
- Rayons 3/4/6/10 px ; app dense (texte 13 px, lignes 28 px)
- Mouvement du logiciel : 160 ms, `cubic-bezier(0.2, 0.8, 0.2, 1)` ; pièces 180 ms
- Thème clair disponible (fond `#f3f2ef`)

## 3. Tableau des décisions

| Besoin validé | Appui | Ce que ça change | Choix |
|---|---|---|---|
| Donner envie d'installer, entre amis | Distribution par le dossier Drive | Récit, quantité d'info, fin | Récit « problème → 5 réponses → logo » ; fin sur le logo + « Windows · français, English, Türkçe » ; pas de prix ni d'appel commercial |
| Joueurs de club et joueurs sérieux | Fonctions de préparation et d'analyse | Scènes, vocabulaire, ordre | Vocabulaire de joueur (gaffe, précision, cadence) ; ordre : la base → chercher → importer → jouer avec Heumas → analyser |
| 5 fonctions | Résumé validé | États d'écran à capturer, plans | Un plan par fonction (~4–5 s), un seul mouvement principal par plan ; plans courts de titre entre les blocs |
| 40 s, 1920×1080, FR + TR | Résumé validé | Nombre de plans, densité des textes | 8 à 10 plans ; textes ≤ 7 mots ; tous les textes dans un seul tableau pour sortir la version turque sans retoucher le montage. Captures de l'interface en français pour les deux versions (à revoir si l'interface turque est jugée nécessaire pour la version turque) |
| Musique + bruitages, pas de voix | Résumé validé | Rythme, silences | Analyse du tempo avant le découpage ; coupes sur le temps ; bruitages de pièce (pose, prise) aux moments clés ; version sans musique livrée aussi |
| Vraies parties publiques | Résumé validé | Captures, nettoyage, relecture finale | Capture dans le vrai logiciel ; « Mega Database 2026 » renommé ; ni ChessBase ni lichess à l'écran ; relecture image par image avant livraison |
| Style visuel | Repères du § 2 | Couleurs, matières, transitions | À choisir parmi les directions du § 4 |

## 4. Style visuel

Trois directions proposées (texte), avant les images de comparaison :

- **A. Salle d'analyse** — tout dans le thème sombre du logiciel ; Inter demi-gras ; accent bleu seul ; panneaux réels en 2.5D, un panneau héros soulevé par plan ; coupes nettes sur le temps.
- **B. L'échiquier comme scène** — base A + les cases beige/brun deviennent le langage des transitions et des titres (volets case par case, pièces qui glissent) ; couleurs des signes (!! vert, ?? rouge) comme seuls accents.
- **C. Données en mouvement** — met en scène la masse : compteur qui défile jusqu'à 11 741 260, mur de lignes de parties en 3D, courbe d'évaluation qui se dessine ; chiffres en Cascadia Mono ; bleu + couleurs de cadence.

Images de comparaison (A et B retenus pour la comparaison) : `promo/styleframes/` — HTML
source, `png/` (1920×1080, rendu Edge sans fenêtre via `render.sh`), planche
`comparaison-A-B.png` (`planche.py`). Captures existantes, « Mega Database » hors cadre.
Le logiciel n'a pas encore de logo (icône Tauri par défaut) : les marques des images de fin
sont des propositions.

Choix : **A. Salle d'analyse** (validé par Pierre le 22 novembre 2026). Tokens : § 2. Accent
unique bleu `#6aa5e6` ; couleurs d'état du logiciel (cadences, analyse assistée, signes)
seulement là où le logiciel les affiche. Marque de fin : carré 2×2 bleu + « Chess DB » (Inter
720), proposition à confirmer avec le découpage.

## 5. Fonctions et plans

Validé par Pierre le 22 novembre 2026, tel quel. Import : Lichess, Chess.com, TWIC nommés en
texte simple, sans logo, dans ce seul plan (exception au § 1 « ni lichess cité »).

| Fonction | Plan proposé (carte · variante) | Plan de rechange | Ce que le plan doit dire | État d'écran nécessaire |
|---|---|---|---|---|
| Ouverture | `blur-slide` | `letterspace-materialize` | La phrase d'ouverture, posée sur fond sombre | Aucun (texte) |
| 1. Millions de parties | `crane-rise-reveal` | `odometer-digit-roll` | D'une seule ligne en gros plan à la liste entière : la masse, et elle reste nette | Liste de la base de maîtres, lignes rapide/blitz colorées, tri par date |
| 2. Recherche | `type-and-filter` | `input-trigger-moves · cursor-performance` | On tape un nom, 11 M → 7 857 parties ; on ouvre une partie | Barre de recherche vide puis « Carlsen, Magnus », résultat filtré |
| Liste → partie | `shot-transitions · mask-wipe` | `shot-transitions · flash-cut` | La ligne cliquée s'agrandit et devient la fenêtre Partie | Ligne choisie + fenêtre Partie de cette partie |
| 3. Import Internet | `bezier-source-converge-merge` | `row-embed` | Lichess, Chess.com, TWIC (en texte, sans logo) convergent vers votre base | Fenêtre d'import Lichess, base cible |
| 4. Heumas | `spotlight-hero-card` (échiquier en héros ; vidéo de l'analyse assistée dans la carte via ClipCard) | `depth-layer-moves · multiplane` | Tenir une pièce : les cases se colorent du meilleur au pire | Enregistrement Heumas net (2x, 30 i/s) |
| 5. Analyse de partie | `chart-live-moves · oscilloscope-stream` | `gauge-readout-moves · tape-scroll-fixed-pointer` | La courbe d'évaluation s'écrit ; la gaffe ressort ; précision 96 % / 97 % | Analyse en cours puis bilan |
| Thèmes | `theme-switch-moves · theme-sweep-toggle` | — | Le même écran passe du sombre au clair | Même partie en thème sombre et clair |
| Fin | `logo-shrink-wordmark-lockup` (carré 2×2 au lieu de l'anneau) | `blur-slide` | Marque + « Windows · Français · English · Türkçe », tenue ≥ 1 s | Aucun |
| Raccords entre fonctions | `shot-transitions · shot-transitions-5` (passage de netteté) | `transition-hidden-cut · invisible-cut` | Passages calmes, cohérents avec le style A | — |

Vidéos existantes (`captures/*.mp4`) : 1600×924 à 25 i/s, trop justes ; à réenregistrer en 2x et 30 i/s.

## 6. Musique

`bgm-tech-house.mp3` (bibliothèque video-shotcraft, Mixkit, licence libre de droits — à
revérifier avant diffusion publique). Analyse : `promo/analysis/` (`analyze.py`,
`beat_data.json`, `grid_drift.json`).

- 123,99 BPM, T = 0,48390 s, t0 = 0,0120 s (phase corrigée sur la grosse caisse : beat_track
  s'était calé sur les contretemps de charleston). Résidu de l'ajustement ±7 ms.
- Grille 1x retenue : dans la partie pleine (≥ 15,5 s), 100 % des temps ont une attaque de
  grosse caisse, écart moyen 10 ms (attaque ~10 ms avant la grille, < ⅓ d'image à 30 i/s).
  Intro : 85 % (passages sans grosse caisse).
- Structure : mesures 0–3 calmes (0,34), 4–7 montée (0,5), **temps 32 (15,50 s) = entrée de la
  pleine énergie**, puis plein jusqu'à ~65 s. Grosses caisses les plus fortes : temps 42, 50, 58,
  66, 74, 78, 86 (débuts de phrases de 8 temps).
- Style A sobre : **aucun choc plein cadre** ; les temps forts animent des éléments, pas la caméra.
- Sons de pièce du logiciel (`static/sounds`, © Sounddogs via lichess) **non utilisés** dans la
  vidéo : licence incertaine pour une vidéo de présentation. Bruitages pris dans la bibliothèque.

## 7. Découpage (proposition)

`b` = numéro de temps ; `beatF(n) = round((0.0120 + n × 0.48390) × 30)`. Durée totale b0–b88 ≈ 42,6 s.
Ordre modifié par rapport au § 3 : l'import passe avant la recherche, pour que le clic sur une
partie trouvée enchaîne directement sur la fenêtre Partie (Heumas, analyse).

| # | Temps (s) | Fonction | Plan | Ce qu'on voit | Textes (FR) | Raccord / bruitages |
|---|---|---|---|---|---|---|
| 1 | b0–b8 (0–3,9) | Ouverture | `blur-slide` | Fond sombre `#141517`, halo bleu discret ; titre mot à mot, sous-titre qui suit avant la fin | « Des millions de parties. » / « Une seule fenêtre pour les comprendre. » | → passage de netteté (C) vers 2 ; musique calme |
| 2 | b8–b20 (3,9–9,7) | Millions de parties | `crane-rise-reveal` | Gros plan ×3,2 sur une ligne (Carlsen – Duda, sélection bleue) ; tenue 20 images ; montée 100 images jusqu'à la liste entière (lignes rapide/blitz colorées) ; 30 images immobiles | Étiquette « 11 741 260 parties » + « Toute la base, sans attendre. » | whoosh à la montée ; → C vers 3 |
| 3 | b20–b34 (9,7–16,5) | Import Internet | `bezier-source-converge-merge` | Fond : fenêtre d'import floutée. 4 sources en texte (Lichess, Chess.com, TWIC, fichiers PGN) reliées par des courbes fines ; elles glissent vers l'icône de la base et sont absorbées **sur b32** (entrée de la pleine énergie) ; les courbes s'effacent | « Lichess, Chess.com, TWIC, PGN. » / « Vos parties arrivent dans votre base. » | montée (riser) b28→b32 ; petit impact à l'absorption ; → C vers 4 |
| 4 | b34–b43 (16,5–20,8) | Recherche | `type-and-filter` | La caméra vient sur la barre de recherche ; « Carlsen, Magnus » tapé à 3 images/lettre ; les lignes non concernées s'effacent en cascade, le compteur passe de 11 741 260 à 7 857 ; une partie remonte à sa place ; double cercle bleu au clic (≈ b42) | « Un joueur, en un instant. » | clavier (coupé à la durée de frappe) ; clic |
| 5 | b43–b46 (20,8–22,3) | Liste → partie | `shot-transitions · mask-wipe` | La ligne cliquée s'agrandit en plein écran ; la fenêtre Partie pousse depuis l'intérieur | — | whoosh rapide |
| 6 | b46–b60 (22,3–29,0) | Heumas | `spotlight-hero-card` | Fenêtre Partie entière ; un faisceau cherche puis se fixe sur l'échiquier ; la caméra pivote de côté ; l'échiquier se soulève et y joue l'enregistrement de l'analyse assistée (pièce tenue, cases vert → rouge) ; deux tours de lumière sur le contour ; reposé **sur b58** | Annotation dans le même espace 3D : « Heumas · analyse assistée » / « Tenez une pièce. » | whoosh au soulèvement, scintillement au contour, claquement doux au repos ; → C vers 7 |
| 7 | b60–b72 (29,0–34,9) | Analyse de partie | `chart-live-moves · oscilloscope-stream` | Panneau d'analyse sous l'échiquier : la courbe d'évaluation s'écrit de gauche à droite ; **une seule** pointe sur l'erreur (30…Rh8?, couleur `?`) sur b66 ; précision 96 % / 97 % ; ≥ 36 images immobiles | « Chaque erreur, trouvée. » / « Précision de chaque joueur. » | tic d'alerte sur la pointe |
| 8 | b72–b77 (34,9–37,3) | Thèmes | `theme-switch-moves · theme-sweep-toggle` | Même partie ; une ligne en biais balaie l'écran du sombre au clair (38 images), tenue | « Sombre ou clair. » | whoosh long |
| 9 | b77–b88 (37,3–42,6) | Fin | `logo-shrink-wordmark-lockup` | Un grand damier en contour bleu se resserre en carré 2×2 (pose **sur b80**), qui se décale ; « Chess DB » lettre par lettre ; ligne des langues ; tenue ≥ 2 s | « Chess DB » / « Windows · Français · English · Türkçe » | riser b74→b80, impact à la pose, scintillement ; musique en fondu b84→b88 |

Captures à faire (après validation) : liste de la base (avec ligne sélectionnée, gros plan 4x),
fenêtre d'import, recherche avant/après, fenêtre Partie (thème sombre et clair, même mise en
page), panneau d'analyse + bilan, enregistrement Heumas 2x 30 i/s. Base renommée.

Code de référence (à lire en entier avant chaque plan) : `demos/typography/blur-slide/BlurSlide.tsx`,
`demos/opening/crane-rise-reveal/CraneRiseReveal.tsx`,
`demos/ui-entrance/bezier-source-converge-merge/BezierSourceConvergeMerge.tsx`,
`demos/interaction/type-and-filter/TypeAndFilter.tsx`, `demos/transition/shot-transitions/MaskWipeReal.tsx`,
`demos/transition/shot-transitions/FocusHandoffTransition.tsx`, `demos/opening/spotlight-hero-card/SpotlightHeroCard.tsx`
(+ `assets/lib/ClipCard`), `demos/data/chart-live-moves/OscilloscopeStreamV2.tsx`,
`demos/interaction/theme-switch-moves/ThemeSweepToggle.tsx`,
`demos/outro/logo-shrink-wordmark-lockup/LogoShrinkWordmarkLockup.tsx`.

## 8. Fabrication — écarts et décisions (pour la relecture)

- Captures : vrai logiciel (version release du 22/11, WebView2 piloté), émulation 1920×1080, 2x
  (lignes et échiquier en 4x). « Mega Database 2026 » remplacé par « Base de maîtres » dans le DOM
  avant chaque capture (aucune donnée de l'utilisateur modifiée). L'analyse a été lancée sur une
  copie « hors base » (rien n'est enregistré dans la base).
- Partie choisie : Carlsen – Ding, Sinquefield Cup 2019, départage (0-1), trouvée par la recherche
  « Carlsen, Magnus ». Heumas montré sur la position après 18…♘xd3 : dame tenue en d1, cases
  colorées (vraie capture), puis 19.♕xd3, le coup réellement joué.
- Analyse : bilan réel Stockfish 19 « Équilibrée » — Carlsen 86 %, Ding 91 % ; l'événement unique
  est la gaffe 33.♕xa6?? (demi-coup 65). Le découpage citait 30…Rh8? et 96/97 % d'une autre partie :
  remplacé par les données de la partie réellement montrée.
- Plan 3 : le titre affiché est « Vos parties arrivent dans votre base. » ; les quatre sources
  (Lichess, Chess.com, TWIC, Fichiers PGN) sont écrites sur les pastilles (éviter le doublon).
- Plan 4 : ligne ajoutée « 11 741 260 → 7 857 » (le compteur de la vraie liste est trop petit à l'écran).
- Plan 7 : la courbe est la capture réelle, dévoilée par une tête d'écriture qui avance (comme
  pendant l'analyse dans le logiciel) au lieu d'un défilement continu.
- Plan 9 : état « spectacle » = damier 8×8 en contour bleu, état net = marque 2×2.
- Son : décalage de sortie mesuré +42,3 ms (AAC 48 kHz, Remotion 4.0.484), compensé
  (timeline.ts, Sound.tsx). Coupes recontrôlées sur le rendu : écart max 1,2 image.
- Langues : captures de l'interface en français dans les deux versions (décision § 3).

### Corrections après la relecture indépendante (rapport : video/out/review/RAPPORT.md)

- Dernière image vide corrigée ; plan 8 allongé (temps 72→78), plan 9 = temps 78→90 :
  la marque tient ≈ 1,9 s ; musique en fondu temps 86→90. Durée totale 43,6 s.
- Plan 6 : cases colorées visibles ≈ 1,9 s (immobiles ≈ 1,3 s) avant le glissé ; sous-titre
  ramené à 7 mots (« Vert : le meilleur coup. Rouge : à éviter. »).
- Plan 3 : titre approuvé rétabli (« Lichess, Chess.com, TWIC, PGN. ») + sous-titre ; pause de
  44 images avant la convergence (sources immobiles et lisibles).
- Plan 4 : la caméra cadre le champ pendant la frappe (texte ≈ 35 px), puis recule sur la liste ;
  le compteur reste immobile ≈ 1,2 s.
- Plan 2 : légende complète ≈ 1,5 s ; libellé « Base de 11 741 260 parties » (la base n'est pas
  fournie avec le logiciel).
- Plan 8 : cadrage sans recadrage, cartouche en bas à droite, état clair immobile.
- Textes du plan 7 portés à ≥ 32 px ; bordure du volet du plan 5 retirée ; impact final baissé.
- Écarts assumés : liste triée par Elo (plus lisible que par date) ; clic de la recherche
  ≈ 1 temps avant le temps 43 pour laisser la poussée caméra ; montée (riser) du plan 3 et
  « tic » du plan 7 remplacés (la musique porte déjà la montée ; bass-hit plus lisible sur le
  rythme). La recherche par position, citée au § 1, n'a pas de plan : elle n'était pas dans le
  découpage validé (§ 7).
