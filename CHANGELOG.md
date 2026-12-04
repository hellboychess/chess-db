# Chess DB : nouveautés

*[English](CHANGELOG.en.md) · Français · [Türkçe](CHANGELOG.tr.md)*

Programme de base de parties d'échecs pour Windows, entre ChessBase et lichess.
Les nouveautés les plus récentes sont en haut. Pour mettre à jour, fermez Chess DB
puis lancez le nouveau programme d'installation : vos bases et vos réglages sont
conservés.

## 4 décembre 2026

**Commentaires de l'IA**
- Dans la fenêtre d'analyse, case **Ajouter les commentaires de l'IA** : après l'analyse du moteur, l'IA
  active commente la partie (introduction, commentaires des coups, bilan en quelques points), avec le
  niveau de **réflexion** choisi (Faible, Moyen, Élevé) et le coût estimé avant de lancer.
- Aussi pour une **sélection de parties** ou une base : nombre de requêtes et coût estimés, confirmation,
  puis les parties commentées une à une. Les commentaires de l'IA s'ajoutent à ceux qui existent déjà.
- Correction : avec une clé d'API Anthropic, les commentaires échouaient (« Invalid schema … code 400 »).

**Analyse du moteur**
- Les signes, commentaires et variantes du moteur sont ajoutés **automatiquement** à la partie : à la
  fin de l'analyse dans la fenêtre Partie (le bouton « Ajouter les annotations » disparaît), et pour
  chaque partie d'une sélection, y compris celles qui avaient déjà été analysées.
- Analyse d'une sélection : le réglage **Cœurs** est maintenant pris en compte. Les cœurs choisis sont
  partagés entre les **moteurs en parallèle** (jamais plus de moteurs que de parties) ; un lot de
  quelques parties va aussi vite que l'analyse depuis la fenêtre Partie.

**Imprimer**
- Nouvelle mise en page : coups et en-têtes en Franklin Print, noms complets des joueurs avec leur Elo,
  ligne de l'ouverture en italique ; lieu et ouverture en 9 pt.
- **Paramètres › Impression** : **Mise en page des parties** (à la suite, ou une partie par page) et
  **Police des figurines et des signes** (automatique, Unicode, ou une police FigurineCB installée).
- Le bilan de l'IA s'imprime en liste à puces, chaque point sur sa ligne.

**Partie et notation**
- Les coups cités dans les commentaires (`Cc5+`, `5...Fe7`) s'affichent en figurines.
- Zone **Référence** : **Copier la partie en variante dans la partie courante**, terminée par l'en-tête
  de la partie citée.

**Accueil**
- **Ouvrir un fichier PGN…** : une base à son nom est créée et ouverte. Dans les Paramètres, **Associer
  les .pgn à Chess DB** pour les ouvrir d'un double-clic.
- Bouton **Nouvelle partie** pour jouer depuis la position initiale.

## 3 décembre 2026

**Intelligence artificielle**
- Nouvelle section **Paramètres › Intelligence artificielle** : fournisseurs Anthropic, OpenAI, Mistral,
  OpenRouter, Gemini, tout service compatible OpenAI, et **Claude (abonnement)**.
- Les clés d'API sont gardées dans le gestionnaire d'identifiants de Windows, jamais dans un fichier.
- Liste des modèles avec contexte et prix par million de jetons (« prix inconnu » sinon), bouton **Tester**.
- **Claude (abonnement)** utilise votre Claude Code installé et connecté, avec les limites de votre abonnement.

**Imprimer en PDF ou en Word**
- **Fichier › Imprimer…** dans la fenêtre Partie (modifications non enregistrées comprises) ;
  dans la fenêtre Base, **Fichier** ou **clic droit** sur la sélection : titre et sous-titre, bloc de
  titre en haut de la première page, puis les parties à la suite, séparées par un filet.
- Le format se choisit dans la boîte d'enregistrement : **Documents PDF** ou **Documents Word** (.docx,
  modifiable, police EB Garamond incorporée).
- Mise en page de livre en deux colonnes (EB Garamond), avec des diagrammes aux seuls coups marqués.
- Nouveau marqueur **Diagramme** (barre des signes, clic droit sur un coup) pour imposer un diagramme.
- **Paramètres › Impression › Taille des diagrammes** : ajustée à la colonne, en pourcentage, ou largeur
  fixe en cm ou en px.
- Figurines FigurineCB si la police est installée et incorporable.

**Moteurs**
- La mémoire **Hash** d'un moteur est plafonnée à la moitié de la mémoire vive de l'ordinateur : une
  valeur trop grande n'empêche plus le moteur de démarrer.
- Quand un moteur s'arrête sur une erreur, son message est affiché dans le panneau du moteur.

## 28 novembre 2026

**Une icône bien à Chess DB**
- Chess DB a maintenant sa propre icône (fenêtre, barre des tâches, raccourci, installateur).

## 22 novembre 2026 (suite)

**Heumas : la saisie assistée, comme dans ChessBase**
- Un **clic sur une pièce** qui a plusieurs coups joue son meilleur coup ; un
  **clic sur une case** où plusieurs pièces peuvent aller joue le meilleur coup vers
  cette case. C'est un petit moteur intégré qui choisit, sans rien à installer.
- Pas le bon coup ? **Clic droit** pour le reprendre, puis **recliquez au même
  endroit** : Heumas propose le 2ᵉ meilleur, puis le 3ᵉ… avant de revenir au premier.
- **Analyse assistée** : tenez une pièce enfoncée un instant, ses cases d'arrivée se
  colorent du vert (meilleur coup) au rouge (mauvais coup). Relâchez sans bouger
  pour ne rien jouer, ou glissez la pièce vers la case choisie.
- Glisser une pièce reste une saisie manuelle.
- Bouton dans la barre d'outils de la fenêtre Partie, case dans le menu Partie ;
  dans Paramètres › Échiquier : Heumas, sa profondeur de calcul (1 à 8) et
  l'analyse assistée.

**Menace du moteur**
- Touche **x**, ou la cible à droite du nom du moteur : le moteur montre ce que
  l'adversaire jouerait s'il pouvait rejouer tout de suite (le camp au trait passe
  son tour). La cible et la flèche passent au rouge ; x à nouveau pour revenir à
  l'analyse normale. Impossible quand le roi est en échec.

**Listes de parties**
- Les parties **rapides** et **blitz** sont colorées sur toute la ligne (vert-bleu
  et orange), avec une petite légende en bas de la liste.
- Le bilan de l'analyse est mieux séparé de la notation.

## 22 novembre 2026 (après-midi)

**Import depuis Internet**
- Nouvelle fenêtre « Importer depuis Internet » : à l'Accueil, bouton **Internet**
  ou menu Fichier ; dans une fenêtre Base, menu Fichier ou bouton **Internet**.
- On choisit la base de destination : une base existante, ou une **nouvelle base**
  créée pour l'occasion, avec un nom proposé (« The Week in Chess »,
  « Lichess pseudo », « Chess.com pseudo »).
- **The Week in Chess** : tous les numéros depuis 2012 (n° 920), seulement le
  dernier, à partir d'un numéro ou d'une date, ou les nouveaux numéros depuis le
  dernier import. Chaque base retient le dernier numéro qu'elle a reçu.
- **Parties d'un joueur Lichess ou Chess.com** : on cherche le pseudo, une fiche
  s'affiche (titre, parties et classement par cadence), puis on importe toutes ses
  parties, celles depuis une date, ou les nouvelles depuis le dernier import.
  Choix des cadences (bullet, blitz, rapide, longue, correspondance), parties
  classées seulement, temps à la pendule gardé ou non. Les parties déjà dans la
  base sont laissées de côté ; les variantes (Chess960…) ne sont pas importées.
- Pendant l'import, la fenêtre peut être masquée : la barre d'état suit
  l'avancement, un clic la rouvre. « Arrêter » garde ce qui est déjà importé.

## 22 novembre 2026 (matin)

**Langues**
- Interface en **français, anglais et turc**, au choix dans les Paramètres
  (changement immédiat, sans redémarrer). Par défaut, la langue de Windows.
- Langue des **noms d'ouvertures** réglable à part (par exemple interface en
  français et ouvertures en anglais).
- Les commentaires écrits par l'analyse (« Gaffe. Cc3 était meilleur. ») suivent la
  langue de l'interface.
- Programme d'installation en français, anglais et turc.

**Joueurs**
- Menu contextuel (clic droit) sur un joueur.
- **Rapport sur un joueur** : une page web avec son score, ses cadences, ses
  ouvertures préférées, ses adversaires les plus fréquents et ses plus fortes
  oppositions, avec chaque couleur. Les liens de la page ouvrent les parties dans
  Chess DB.
- Sons du coup et de la prise repris de lichess.

## 21 novembre 2026

- Premier **programme d'installation** pour Windows.

## 19 novembre 2026

**Analyse**
- **Analyse de toute une partie** façon lichess : courbe d'évaluation sous
  l'échiquier, imprécisions, erreurs et gaffes de chaque joueur, précision, meilleur
  coup ajouté en variante. L'analyse est enregistrée dans la base.
- Analyse d'une **sélection de parties ou d'une base entière**, avec la durée
  estimée avant de lancer.
- Trois profils d'analyse par moteur (Rapide, Équilibrée, Profonde) et options des
  moteurs expliquées.
- Flèche du meilleur coup ; export PGN avec les évaluations.

**Échiquier et saisie**
- Les flèches et cercles dessinés sont gardés dans la partie.
- Signe du coup (!!, !, ?…) affiché sur l'échiquier, comme sur lichess.
- Un clic sur une pièce qui n'a qu'un coup possible le joue ; promotion
  automatique en dame (option).
- Barre d'actions rapides dans chaque fenêtre et barre des signes d'annotation.
- « Commentaire avant le coup » (Ctrl+Maj+A).

**Bases**
- **Cadence** de chaque partie (blitz, rapide, longue) : liste colorée et recherche
  par cadence ; recherche inversée.
- **Recherche des doublons** d'une base.
- Onglet **Tournois** ; base temporaire « Presse-papiers » (toutes les parties d'un
  tournoi ou d'un joueur d'un clic droit).

## 18 novembre 2026

- **Fenêtre Partie façon lichess** : joueurs et Elo autour de l'échiquier, jauge
  d'évaluation, zone Moteur, zone Référence (parties de la position).
- **Entretien des bases** : compactage, copie de sauvegarde et restauration,
  renommer, supprimer.
- **Copier vers une base** (une sélection de parties, ou toutes celles d'une
  position).
- Ouverture rapide des très grosses bases (essai sur 11,7 millions de parties).

## 17 novembre 2026

- **Enregistrer** une partie (Ctrl+S), en-tête, nouvelle partie, suppression
  annulable.
- **Copier, coller, exporter** en PGN (une partie, une sélection, une base).
- **Recherche multi-critères** (joueurs, tournoi, dates, Elo, ECO, résultat…).
- **Arbre des ouvertures** et statistiques de la position.
- **Recherche de position** et noms d'ouvertures (classification lichess,
  traduite).
- **Moteurs UCI** (Stockfish, Lc0…) : plusieurs lignes, insertion en variante.
- Onglet **Joueurs**, bases multiples et fenêtres séparées (Accueil, Base, Partie).
- Échiquier interactif, notation complète (variantes, commentaires, signes),
  menu de la notation façon ChessBase.

## 16 novembre 2026

- Premières versions : import de fichiers PGN (commentaires, variantes et signes
  compris), liste des parties, échiquier et notation.
