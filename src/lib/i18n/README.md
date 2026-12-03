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
| fournisseur (d'IA) / clé API | provider / API key |
| modèle (d'IA) / jetons | model / tokens |
| commentaire IA / introduction (d'une partie) | AI comment / introduction |
| légende (d'un diagramme) | caption |
| niveau de réflexion (Faible / Moyen / Élevé) | reasoning level (Low / Medium / High) |
| théorie connue | known theory |
| Fichier, Édition, Partie, Moteurs, Affichage, Fenêtre, Aide | File, Edit, Game, Engines, View, Window, Help |

## Turc

Fichiers `tr/<section>.ts`, même forme que `en/` (`Translation<typeof fr>`), réunis
dans `tr.ts`. Pas de noms d'ouvertures en turc (lichess n'en a pas) : l'interface
turque affiche les noms anglais, et le turc n'est pas proposé pour le réglage « Noms
d'ouvertures » (`locales.tr.openings = false`).

### Conventions

- **Registre** : boutons et menus à l'impératif court, comme Windows en turc
  (« Kaydet », « İptal », « Kapat ») ; phrases au vouvoiement (« Kaydedin », « Seçin »).
- **Majuscules** : seulement au premier mot (« Veritabanı bakımı »), avec le bon İ/ı.
- **Paramètres et suffixes** : jamais de suffixe collé à un paramètre (`{name}'e`
  dépend de l'harmonie vocalique du nom) : tourner la phrase autrement
  (« “{name}” veritabanı silinsin mi? », « Konum: {name} »).
- **Pluriels** : après un nombre, le nom reste au singulier :
  `{ one: "{count} oyun", other: "{count} oyun" }`.
- **Ponctuation** : guillemets “ ”, pas d'espace avant « : ; ! ? ».
  Pourcentage devant le nombre : « %{percent} ».
- **Touches** : comme sur les claviers turcs : Ctrl, Shift, Alt, Enter, Del, Esc, Home,
  End ; « Ctrl+Maj+F » → « Ctrl+Shift+F ». Clic droit : « sağ tık » ; double-clic :
  « çift tık » ; molette : « fare tekerleği ».
- **Unités** : MB, GB, KB ; « s » (saniye), « dk » (dakika), « sa » (saat), « g » (gün).
- **Notation des coups** : lettres anglaises (Nc3), pas de lettres turques.
- **Ne pas traduire** : comme pour l'anglais (PGN, FEN, UCI, ECO, Elo, ChessBase…).

### Glossaire

| Français | Turc |
|---|---|
| base (de parties) / Mes bases | veritabanı / Veritabanlarım |
| partie / joueur / tournoi | oyun / oyuncu / turnuva |
| lieu / ronde / date | yer / tur / tarih |
| cadence (blitz, rapide, classique) | zaman kontrolü (blitz, hızlı, klasik) |
| coup / demi-coup | hamle / yarım hamle |
| variante / ligne principale | varyant / ana varyant |
| commentaire / annotations | yorum / açıklamalar |
| symbole d'appréciation | hamle değerlendirme işareti |
| en-tête | oyun bilgileri |
| Blancs / Noirs ; trait aux Blancs | Beyaz / Siyah ; hamle sırası Beyazda |
| mat / pat / nulle | mat / pat / berabere |
| roque, petit / grand roque | rok, kısa / uzun rok |
| prise en passant / promotion | geçerken alma / terfi |
| roi, dame, tour, fou, cavalier, pion | şah, vezir, kale, fil, at, piyon |
| aile roi / aile dame | şah kanadı / vezir kanadı |
| colonne / diagonale / centre | dikey hat / çapraz / merkez |
| ouverture / milieu de partie / finale | açılış / oyun ortası / oyun sonu |
| échiquier / position / position de départ | tahta / pozisyon / başlangıç pozisyonu |
| mise en place d'une position | pozisyon kurma |
| figurines (police) | taş simgeleri |
| arbre des ouvertures / zone Référence | açılış ağacı / Referans paneli |
| index des positions / recherche de position | pozisyon dizini / pozisyon arama |
| moteur / analyse / évaluation / précision | motor / analiz / değerlendirme / doğruluk |
| Analyser la partie | Oyunu analiz et |
| fournisseur (d'IA) / clé API | sağlayıcı / API anahtarı |
| modèle (d'IA) / jetons | model / belirteç |
| commentaire IA / introduction (d'une partie) | yapay zekâ yorumu / giriş |
| légende (d'un diagramme) | diyagram açıklaması |
| niveau de réflexion (Faible / Moyen / Élevé) | düşünme düzeyi (Düşük / Orta / Yüksek) |
| théorie connue | bilinen teori |
| imprécision / erreur / gaffe | yanlışlık / hata / büyük hata (comme chess.com ; le Rust écrit les mêmes) |
| presse-papiers (base) | Pano |
| copie de sauvegarde / compactage / doublons | yedek / sıkıştırma / yinelenen oyunlar |
| corbeille | Geri Dönüşüm Kutusu |
| fenêtre Accueil / Base / Partie | Ana sayfa / Veritabanı / Oyun penceresi |
| Paramètres | Ayarlar |
| Fichier, Édition, Partie, Moteurs, Affichage, Fenêtre, Aide | Dosya, Düzen, Oyun, Motorlar, Görünüm, Pencere, Yardım |
