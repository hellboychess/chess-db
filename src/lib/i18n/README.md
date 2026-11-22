# Traduction de l'interface

Module maison, sans étape de compilation : `index.svelte.ts` (fonctions), `fr.ts`
(catalogue de référence, réuni depuis les sections de `fr/`), `en.ts` (anglais).
Modèle complet : `src/lib/components/shell/SettingsDialog.svelte`.

## Écrire un texte

```svelte
<script lang="ts">
  import { fmt, t } from "$lib/i18n/index.svelte";
</script>

<h2>{t("home.title")}</h2>
<Button title={t("home.delete.hint")}>{t("common.delete")}</Button>
<p>{t("home.delete.confirm", { name: base.name })}</p>
<p>{t("common.games", { count: base.games })}</p>   <!-- « 1 partie », « 1 234 parties » -->
<span>{fmt(size / 1e6, { maximumFractionDigits: 1 })} Mo</span>
```

- **Tout texte visible** passe par `t()` : contenu, `title=`, `aria-label=`,
  `placeholder=`, titres de boîtes de dialogue, menus, messages de la barre d'état,
  titres et filtres des sélecteurs de fichiers, textes des `confirm()`.
- **Ne pas traduire** : notation des coups, noms de tags PGN écrits dans un fichier,
  noms propres (ChessBase, lichess, Stockfish, FigurineCB…), clés `localStorage`,
  noms d'évènements, CSS, commentaires du code, `console.*`. Les messages d'erreur
  qui viennent du Rust restent tels quels (étape L3). Pas touche à `src/lib/mock/`
  (aperçu seulement) ni à `src/routes/design/` (maquettes).
- **Unités** : « Mo », « Go », « s » font partie du texte : `t("x.size", { size: fmt(n) })`
  avec `"{size} Mo"`, ou une clé à part (« Mo » se dit « MB » en anglais).
- **Raccourcis clavier** affichés (« Ctrl+Maj+S ») : à traduire aussi (Maj = Shift).
- **Phrase avec du balisage** (touches `<kbd>`, lien) : la phrase reste entière dans
  le catalogue avec un emplacement `{keys}`, et `tParts()` la découpe ; voir l'exemple
  dans `index.svelte.ts` (et le message de base vide de `GameList.svelte`).

## Clés

- Forme `section.zone.texte`, en camelCase : `home.delete.confirm`, `base.status.selected`.
- Chaque section de `fr/` n'accepte que son préfixe (`home.`, `base.`…) : le type
  `Section<"home">` refuse toute autre clé, donc deux sections ne peuvent pas se
  marcher dessus.
- `common.` : mots partagés (Annuler, Fermer, Blancs…). Les réutiliser plutôt que
  de recréer « Annuler » dans chaque section.
- Une phrase entière par clé, avec ses paramètres : jamais de morceaux collés
  (`t("a") + nom + t("b")`), l'ordre des mots change d'une langue à l'autre.
- Paramètres : `{nom}`. Le texte français décide des paramètres exigés : t()
  refuse un appel où il en manque un ou en a un de trop.

## Pluriels

```ts
"base.status.selected": { one: "{count} partie sélectionnée", other: "{count} parties sélectionnées" },
```

`count` choisit la forme (Intl.PluralRules : en français, 0 et 1 prennent « one »).
Remplacer les `partie{n > 1 ? "s" : ""}` par un pluriel de ce genre.

## Nombres et dates

- `n.toLocaleString("fr-FR")` → `fmt(n)` ; avec options : `fmt(n, { maximumFractionDigits: 1 })`.
- `date.toLocaleString("fr-FR", opts)` / `toLocaleDateString` → `fmt(date, opts)`.
- `new Intl.Collator("fr", …)` → `collator(…)`.
- Un nombre passé en paramètre de `t()` est écrit selon la langue automatiquement.

## Réactivité (changement de langue à la volée)

`t()` et `fmt()` lisent le réglage de langue : appelés dans un gabarit, un `$derived`
ou une fonction appelée par le gabarit, le texte suit la langue sans rien faire.

Piège : une **constante de module** calculée une fois (`const noms = { a: t("…") }`
au niveau du fichier) ne changerait plus. Y ranger la **clé**, typée `PlainKey`
(clé d'un texte sans paramètre), et traduire au moment d'afficher :

```ts
export const speedNames: Record<Speed, PlainKey> = { fast: "settings.speed.fast" };
// gabarit : {t(speedNames[s])}
```

Même chose pour les menus construits une fois : les construire dans une fonction ou
un `$derived`.

## Messages venant du Rust

Le Rust n'écrit pas de phrases : `crate::msg!("backend.engine.notFound", path = p)`
produit une chaîne JSON `{"$msg":"backend.engine.notFound","path":"…"}` (voir
`src-tauri/src/i18n.rs`). `api.ts` traduit toute chaîne de cette forme à son arrivée
(réponses, erreurs, évènements), même au milieu d'un texte ou en paramètre d'un autre
message. Les textes sont dans la section `fr/backend.ts`. Un message encore écrit en
français dans le Rust s'affiche tel quel.

- Sans paramètre, `msg!("backend.x")` est une constante `&'static str` (comparable).
- Un nombre passé tel quel (`count = n`) est écrit selon la langue par l'interface.
- Une erreur venue d'ailleurs (système, autre étape) : paramètre `error = e.to_string()`.
- Tests Rust : `crate::i18n::is_msg(&err, "backend.x")` plutôt que `contains("texte")`.

## Anglais

Fichiers `en/<section>.ts` : un par section de `fr/`, même nom de fichier et même
nom d'export, typé `Translation<typeof fr>` (exactement les clés de la section
française). `en.ts` les réunit en un `Catalog`. Contrôle : `npm run check:i18n`
(paramètres identiques, pluriels, traces de français), en plus de `npm run check`.

### Conventions

- **Anglais britannique** (balise `en-GB`) : colour, analyse, analysed, centre,
  behaviour, favourite, licence (nom). Mais « program » (logiciel).
- **Ton** : court et direct, comme le français ; point final là où le français en met
  un. Majuscule au premier mot seulement (« Database maintenance », pas « Database
  Maintenance »), sauf noms propres.
- **Ponctuation** : guillemets “ ” (et ‘ ’ à l'intérieur) au lieu de « » ; pas d'espace
  avant « : ; ! ? ». Points de suspension « … » gardés (un seul caractère).
  Chemins de menus avec « › » : « File › Maintenance ».
- **Touches** : Maj → Shift, Suppr → Del, Entrée → Enter, Échap → Esc, Origine → Home,
  Fin → End, Retour arrière → Backspace ; Ctrl, Alt, F1… inchangés
  (« Ctrl+Maj+F » → « Ctrl+Shift+F »).
- **Unités** : Mo → MB, Go → GB, ko → KB, « s » (secondes) inchangé.
- **Pluriels** : `{ one, other }` en anglais ; 0 prend « other » (« 0 games »). Garder
  `{count}` dans chaque forme sauf raison précise.
- **Paramètres** : mêmes `{noms}` que le français, placés où la phrase anglaise les veut.
- **Ne pas traduire** : notation des coups, noms de tags PGN (Event, Site, ECO…), noms
  propres (ChessBase, lichess, Stockfish, FigurineCB, Windows, UCI, PGN, FEN, Elo).

### Glossaire

| Français | Anglais |
|---|---|
| base (de parties) | database |
| Mes bases | My databases |
| partie | game |
| joueur | player |
| tournoi | tournament (le tag Event aussi, comme ChessBase) |
| lieu | site |
| ronde | round |
| cadence (blitz, rapide, classique) | time control (blitz, rapid, classical) |
| coup / demi-coup | move / half-move |
| variante / sous-variante | variation / sub-variation |
| ligne principale | main line |
| commentaire (texte) | comment |
| annotations (commentaires, variantes, symboles) | annotations |
| symbole d'appréciation (!, ?…) | move assessment symbol |
| en-tête | header |
| Blancs / Noirs | White / Black (« les Blancs gagnent » → « White wins ») |
| trait aux Blancs | White to move |
| mat / pat / nulle | checkmate / stalemate / draw |
| échiquier | board |
| position de départ | starting position |
| mise en place (d'une position) | set up position |
| figurines | figurines |
| ouverture | opening |
| arbre (des ouvertures) | opening tree (onglet : Tree) |
| zone Référence | Reference panel |
| index des positions | position index |
| recherche de position | position search |
| moteur / analyse | engine / analysis |
| Analyser la partie | Analyse game |
| imprécision / erreur / gaffe | inaccuracy / mistake / blunder |
| presse-papiers (base) | Clipboard |
| copie de sauvegarde | backup |
| compactage / compacter | compaction / compact |
| doublons | duplicates |
| corbeille | Recycle Bin (Windows) |
| fenêtre Accueil / Base / Partie | Home / Database / Game window |
| Paramètres | Settings |
| Fichier, Édition, Partie, Moteurs, Affichage, Fenêtre, Aide | File, Edit, Game, Engines, View, Window, Help |
