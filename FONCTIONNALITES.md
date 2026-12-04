# Chess DB : fonctionnalités

*[English](FONCTIONNALITES.en.md) · Français · [Türkçe](FONCTIONNALITES.tr.md)*

Chess DB est un programme de bases de parties d'échecs pour Windows. Il range des
millions de parties, les cherche en un instant et aide à les étudier avec un moteur.
Il s'inspire de ChessBase pour la gestion des bases et de lichess pour l'affichage et
l'analyse des parties.

Le programme a trois sortes de fenêtres : l'**Accueil** (la liste de vos bases), une
fenêtre **Base** par base ouverte (la liste de ses parties), et une fenêtre **Partie**
par partie ouverte. Chaque fenêtre a ses menus, une barre d'outils et une barre d'état ;
le menu **Fenêtre** (ou Ctrl+Tab) passe de l'une à l'autre. **F1** montre les
raccourcis clavier de la fenêtre.

## Installation et langues

- Programme d'installation pour Windows, en français, anglais et turc.
- Interface en **français, anglais ou turc**, au choix dans les Paramètres ; par
  défaut, la langue de Windows. Le changement est immédiat.
- **Noms d'ouvertures** dans une langue choisie à part (par exemple interface en
  français et ouvertures en anglais).
- Thème **sombre** ou **clair**.

## Accueil : vos bases

- **Mes bases** : le dossier où le programme range vos bases (modifiable), plus les
  bases **ajoutées** depuis d'autres dossiers et les bases **récentes**.
- Créer une base, ajouter une base existante, la renommer, la retirer de la liste ou
  la supprimer (corbeille de Windows).
- **Base de référence** : une base (par exemple une grosse base de maîtres) qui sert à
  l'arbre des ouvertures et aux parties de référence de chaque position. Elle est
  marquée d'une étoile.
- **Copie de sauvegarde** d'une base et **restauration**.
- Filtre de la liste des bases (Ctrl+F).
- **Ouvrir un fichier PGN…** directement : une base à son nom est créée et ouverte. Dans les
  Paramètres, **Associer les .pgn à Chess DB** pour les ouvrir d'un double-clic.
- Bouton **Nouvelle partie** pour jouer depuis la position initiale.

## Faire entrer des parties

- **Import de fichiers PGN**, même très gros (plusieurs millions de parties), avec
  les commentaires, les variantes et les signes d'annotation. Les parties illisibles
  sont signalées.
- **Import depuis Internet**, dans une base existante ou dans une nouvelle base :
  - **The Week in Chess** : tous les numéros depuis 2012, seulement le dernier, à
    partir d'un numéro ou d'une date, ou les nouveaux numéros depuis le dernier
    import ;
  - **parties d'un joueur Lichess ou Chess.com** : fiche du joueur (titre, parties
    et classement par cadence), puis toutes ses parties, celles depuis une date ou
    les nouvelles depuis le dernier import ; choix des cadences, parties classées
    seulement, temps à la pendule gardé ou non ; les parties déjà présentes sont
    laissées de côté.
- **Coller** dans une base des parties copiées d'une autre base, ou un texte PGN
  copié ailleurs (site, ChessBase…).

## Fenêtre Base : la liste des parties

- Liste rapide même avec des millions de parties : numéro, Blancs, Elo, Noirs, Elo,
  résultat, tournoi, date, ouverture et code ECO, nombre de coups, colonne VCS
  (partie avec variantes, commentaires, symboles).
- Tri sur chaque colonne ; filtres sous les en-têtes ; affichage compact ou aéré.
- **Cadence** de chaque partie (blitz, rapide, longue) : les lignes des parties
  rapides et blitz sont colorées, avec une légende en bas de la liste.
- **Aperçu** à droite : petit échiquier et coups de la partie choisie (molette ou
  flèches pour avancer).
- Onglet **Joueurs** : chaque joueur avec son nombre de parties, son Elo maximal et
  ses années d'activité ; sa fiche donne son score tournoi par tournoi ; Entrée
  montre ses parties.
- Onglet **Tournois** : chaque tournoi par édition, avec son lieu et son nombre de
  parties (les tournois à cheval sur deux années, comme la Rilton Cup, sont
  reconnus).
- **Rapport sur un joueur** : page web avec son score, ses cadences, ses ouvertures
  préférées, ses adversaires les plus fréquents et ses plus fortes oppositions, avec
  chaque couleur ; ses liens ouvrent les parties dans Chess DB.

## Rechercher

- **Recherche rapide d'un joueur** dans la barre d'outils (Ctrl+F), avec les deux
  couleurs.
- **Recherche multi-critères** (F3) : joueurs (couleur indifférente ou non), tournoi,
  lieu, résultat, dates, Elo (des deux joueurs, de l'un ou moyen), codes ECO, nombre
  de coups, cadences, position ; recherche **inversée** (les parties qui ne
  correspondent pas) ; recherches récentes gardées.
- **Recherche de position** : les parties qui passent par la position de l'aperçu,
  transpositions comprises, ou par une position saisie (Ctrl+E), avec le score des
  parties trouvées.
- **Recherche des doublons** : les parties en double sont marquées pour la
  suppression, la version annotée est gardée.

## Travailler sur plusieurs parties

- **Sélection multiple** (Maj, Ctrl, Ctrl+A).
- **Copier / coller** entre bases ; copier met aussi les parties en PGN dans le
  presse-papiers de Windows.
- **Copier vers une base** : une sélection, ou toutes les parties d'une position,
  vers une base existante ou nouvelle.
- **Exporter en PGN** une partie, une sélection, la liste filtrée ou toute la base.
- **Supprimer** des parties : elles sont barrées et peuvent être rétablies jusqu'au
  compactage ; option pour les masquer.
- **Base Presse-papiers** : d'un clic droit, toutes les parties d'un tournoi ou d'un
  joueur réunies dans une base temporaire, que l'on peut ensuite enregistrer comme
  base.
- **Entretien d'une base** : index des positions, vérification, compactage (retire
  pour de bon les parties supprimées).

## Fenêtre Partie

**Échiquier**
- Jouer à la souris : clic puis clic, glisser, ou clic sur la case d'arrivée quand une
  seule pièce peut y aller ; une pièce qui n'a qu'un coup possible le joue d'un clic.
- **Heumas**, la saisie assistée de ChessBase : un clic sur une pièce joue son
  meilleur coup, un clic sur une case le meilleur coup vers cette case ; clic droit
  puis nouveau clic au même endroit : le coup suivant du classement. Profondeur de
  calcul réglable.
- **Analyse assistée** : en tenant une pièce, ses cases d'arrivée se colorent du
  vert (meilleur coup) au rouge (mauvais).
- Un coup absent de la partie crée une **variante**.
- **Flèches et cercles** (clic droit), gardés dans la partie.
- Signe du coup (!!, !, !?, ?!, ?, ??) affiché sur l'échiquier, en couleur comme sur
  lichess.
- Joueurs et Elo au-dessus et au-dessous de l'échiquier ; résultat en couleur.
- Échiquier retournable ; figurines et couleurs des cases au choix ; vitesse des
  pièces réglable ; sons du coup et de la prise (ou vos propres sons).
- **Saisie d'une position** (mise en place des pièces).

**Notation**
- En **colonnes** ou **en ligne** ; ligne principale en gras, variantes entre
  parenthèses, sous-variantes en italique.
- Variantes, commentaires avant et après le coup, signes d'appréciation et
  d'évaluation (y compris les signes de ChessBase).
- Menu contextuel façon ChessBase : signes, commentaire, promouvoir ou supprimer une
  variante, supprimer la suite, tout effacer.
- Variantes repliables (triangle au début de chaque variante).
- Les coups cités dans les commentaires (`Cc5+`, `5...Fe7`) s'affichent en figurines.
- **Barre des signes d'annotation** pour annoter en un clic.
- Navigation au clavier : flèches, Début, Fin, variante voisine (Maj+↑ / Maj+↓) ;
  menu des variantes en avançant.

**Enregistrer**
- **Enregistrer** (Ctrl+S) dans sa base, **Enregistrer sous** une autre base ou une
  nouvelle, **en-tête** de la partie (Ctrl+H), **nouvelle partie**.
- Question avant de fermer une partie modifiée.
- Copier la partie en PGN (Ctrl+C) ; ouvrir une partie copiée d'un site ou de
  ChessBase (Ctrl+V).

**Zones autour de l'échiquier**
- **Moteur**, **Arbre des ouvertures**, **Référence** (parties de la même position dans
  la base de référence, meilleures ou plus récentes) et **Notation** : chaque zone se
  déplace à gauche, à droite ou en bas, se range en onglets, se redimensionne ou se
  ferme.
- **Arbre des ouvertures** : coups joués dans la position, nombre de parties, score,
  Elo moyen, joueurs notables.
- Zone **Référence** : **Copier la partie en variante dans la partie courante** ; la variante se termine
  par l'en-tête de la partie citée.
- Nom de l'**ouverture** (classification lichess) en tête de la notation.

## Imprimer en PDF ou en Word

- **Fenêtre Partie** : **Fichier › Imprimer…** crée un document de la partie telle qu'elle est à l'écran
  (modifications non enregistrées comprises), l'enregistre à l'endroit choisi et l'ouvre.
- **Fenêtre Base** : sélectionnez des parties, puis **Fichier › Imprimer les N parties…** ou
  **clic droit sur une ligne › Imprimer les N parties…**. Une boîte demande le **titre** (obligatoire,
  par défaut le nom de la base) et un **sous-titre** facultatif ; le titre est centré en haut de la
  première page, puis les parties se suivent en deux colonnes, séparées par un filet.
- **PDF ou Word** : le format se choisit dans la boîte d'enregistrement, par le type de fichier
  (**Documents PDF** ou **Documents Word**, .docx). Le fichier Word est modifiable ; la police EB Garamond
  y est incorporée, il a donc le même aspect sur tout ordinateur. Le PDF est produit par le moteur
  d'affichage de Windows (WebView2), sans boîte d'impression.
- **Mise en page de livre** : A4, texte en deux colonnes, commentaires en EB Garamond, coups et en-têtes
  en Franklin Print, figurines dans la notation et les commentaires, même mise en page en PDF et en
  Word. En-tête de chaque partie : noms complets des joueurs avec leur Elo, puis tournoi, lieu et date,
  et le nom de l'ouverture en italique.
- **Mise en page des parties** (Paramètres › Impression) : à la suite, ou une partie par page.
- Le bilan de l'IA s'imprime en liste à puces, chaque point sur sa ligne.
- **Diagrammes** : seulement après les coups que vous avez marqués (voir ci-dessous). Le programme n'en
  ajoute aucun, même pour une partie analysée par le moteur.
- **Marqueur « Diagramme »** : pour imposer un diagramme après un coup de la ligne principale, bouton
  **Diagramme** de la barre des signes d'annotation, ou **clic droit sur le coup › Diagramme**. Une
  petite icône d'échiquier apparaît dans la notation ; le marqueur est conservé dans la partie
  (`[#]` dans le commentaire après le coup).
- **Taille des diagrammes** : **Paramètres › Impression › Taille des diagrammes** : ajustée à la
  colonne (par défaut), un pourcentage de la colonne, ou une largeur fixe en cm ou en px. Une largeur
  fixe plus grande que la colonne est ramenée à la largeur de la colonne (8,05 cm).
- **Figurines** : **Paramètres › Impression › Police des figurines et des signes** : automatique (la
  police **FigurineCB** si elle est installée et si sa licence permet de l'incorporer, sinon la police
  fournie avec le programme), Unicode, ou une police FigurineCB installée au choix.

## Moteurs et analyse

- **Moteurs UCI** (Stockfish, Lc0…) : plusieurs moteurs, options réglables et
  expliquées pour débutant.
- **Analyse en direct** : 1 à 8 lignes, profondeur et vitesse, **jauge d'évaluation**,
  flèche du meilleur coup, une ligne du moteur s'ajoute en variante d'un double-clic.
- **Menace** (touche x) : le meilleur coup de l'adversaire s'il pouvait rejouer.
- **Analyse de toute une partie**, façon lichess : courbe d'évaluation sous
  l'échiquier, imprécisions, erreurs et gaffes de chaque joueur, précision ; le
  meilleur coup est ajouté en variante avec un commentaire. L'analyse est
  enregistrée dans la base et réaffichée sans relancer le moteur.
- Les signes, commentaires et lignes du moteur sont **ajoutés automatiquement** à la partie à la fin
  de l'analyse (à enregistrer ensuite, Ctrl+S).
- Analyse d'une **sélection** ou d'une **base entière**, avec la durée estimée avant de
  lancer ; chaque partie est annotée et enregistrée dans la base, y compris les parties déjà
  analysées.
- **Mémoire (Hash)** d'un moteur plafonnée à la moitié de la mémoire vive de l'ordinateur : une valeur
  trop grande est ramenée à ce plafond au lancement (la fenêtre des moteurs le signale), au lieu de
  empêcher le moteur de démarrer.
- Si un moteur s'arrête sur une erreur, son message est affiché dans le panneau du moteur
  (« arrêté sur une erreur : … »).
- Profils d'analyse **Rapide**, **Équilibrée** et **Profonde**, ou temps fixe par coup.
- Export PGN avec les évaluations ([%eval], lu par lichess).

## Intelligence artificielle

**Paramètres › Intelligence artificielle** : la liste des fournisseurs d'IA et celui qui est actif.

- **Fournisseurs proposés** : Anthropic, OpenAI, Mistral, OpenRouter, Gemini, « Autre
  (compatible OpenAI) » (adresse à saisir) et « Claude (abonnement) ». L'adresse de chaque
  fournisseur est préremplie et modifiable ; vous pouvez en ajouter plusieurs, un seul est actif.
- **Clé d'API** : collez-la, puis **Enregistrer la clé**. Une fois enregistrée, elle n'est plus
  affichée (« clé enregistrée » / « aucune clé »). **Supprimer la clé** l'efface ; supprimer un
  fournisseur efface aussi sa clé.
- **Où est la clé** : dans le gestionnaire d'identifiants de Windows, jamais dans un fichier. Les
  réglages des fournisseurs (nom, adresse, modèle, actif) sont dans `ai.json`, sous
  `%APPDATA%\com.chessdb.app`, et ne contiennent aucune clé. Pour la voir ou l'enlever à la main :
  Panneau de configuration › Gestionnaire d'identification › Informations d'identification
  Windows › Informations d'identification génériques ; l'entrée s'appelle
  `<identifiant du fournisseur>.chess-db` (par exemple `p-18f3a…-0.chess-db`) ; le nom
  d'utilisateur est l'identifiant du fournisseur, le service est `chess-db`.
- **Modèle** : la liste est demandée au fournisseur (**Actualiser la liste**). Chaque modèle
  indique sa taille de contexte en jetons et son prix par million de jetons (entrée / sortie), pris chez
  le fournisseur quand il le donne, sinon dans une table de prix publics fournie avec le programme.
  Si on ne connaît pas le prix, c'est écrit « prix inconnu ».
- **Tester** : pose une question courte au modèle choisi et affiche sa réponse, le modèle réel et la
  durée, ou la cause de l'échec (clé refusée, adresse injoignable, délai de 60 s dépassé).

**Commentaires de l'IA**
- Dans la fenêtre d'analyse, case **Ajouter les commentaires de l'IA** : après l'analyse du moteur, l'IA
  active commente la partie : introduction, commentaires des coups, et un bilan en quelques points à la
  fin.
- **Réflexion de l'IA** : Faible, Moyen ou Élevé (sans effet si le modèle ne la règle pas).
- Le nombre de jetons et le coût sont estimés avant de lancer (pas de coût au jeton avec l'abonnement
  Claude Code).
- Pour une **sélection** ou une base : nombre de requêtes et coût estimés, confirmation, puis les parties
  commentées une à une (barre d'état). Les parties déjà commentées par une IA sont sautées, sauf si on
  coche **Commenter aussi les parties déjà commentées par une IA**.
- Les commentaires de l'IA s'ajoutent à ceux qui existent déjà : rien n'est retiré de la partie.

**Claude (abonnement)**
- Utilise le Claude Code que vous avez installé, dans lequel vous êtes connecté : il faut donc
  l'installer et vous y connecter d'abord. **Vérifier** indique s'il est trouvé, sa version et si
  vous êtes connecté.
- Les limites de votre abonnement s'appliquent ; aucune clé d'API n'est utilisée (les variables
  d'API éventuelles de votre environnement ne lui sont pas transmises). Le modèle se choisit
  parmi quatre alias : celui de Claude Code, sonnet, opus, haiku.
- Chess DB ne voit jamais votre connexion : il lance seulement le programme `claude`, lui donne la
  question, et lit sa réponse. Il ne lit pas le fichier d'identifiants de Claude Code.

## Paramètres

Langue et noms d'ouvertures, thème, figurines, couleurs des cases, coordonnées,
vitesse des pièces, signes sur l'échiquier, flèche du meilleur coup, clic droit
(reprendre le coup ou dessiner), Heumas (profondeur, analyse assistée), promotion
automatique en dame, notation en
colonnes ou en ligne et sa police, sons et volume, liste compacte ou aérée, base de
référence, index des positions automatique, association des fichiers .pgn, évaluations dans l'export
PGN ; à l'impression : taille des diagrammes, mise en page des parties, police des figurines et des
signes ; fournisseurs d'intelligence artificielle.
