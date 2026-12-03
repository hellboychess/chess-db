<script lang="ts">
  // Panneau Notation : joueurs en tête, puis les coups de la partie avec variantes,
  // commentaires et appréciations (NAG). Un clic sur un coup l'affiche.
  // Deux présentations : « en colonnes » (feuille de partie, variantes et
  // commentaires en encart) ou « en ligne » (texte continu : ligne principale en
  // gras, variantes entre parenthèses en maigre, sous-variantes en italique,
  // commentaires en couleur).
  // Clic droit sur un coup (ou touche Menu, Maj+F10) : menu façon ChessBase — signes
  // d'annotation, commentaire, variantes (promouvoir, supprimer, replier), navigation,
  // nettoyage. Les changements restent en mémoire (enregistrement en phase 4).
  // Une variante se replie par le petit triangle placé à son début : il ne reste
  // que son premier coup.
  import { tick } from "svelte";
  import {
    commentParts,
    figurine,
    MOVE_NAG_CODES,
    nagSign,
    OTHER_NAG_CODES,
    POSITION_NAG_CODES,
    sanParts,
    splitNags,
  } from "$lib/chess/notation";
  import ContextMenu, { type ContextEntry, type PaletteButton } from "$lib/components/ui/ContextMenu.svelte";
  import type { MenuItem } from "$lib/components/shell/MenuBar.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { figurineStyle } from "$lib/settings.svelte";
  import Signs from "./Signs.svelte";
  import { lineItems, mainBlocks, visibleComments, type LineItem } from "$lib/chess/tree";
  import type { GameSession } from "$lib/game/session.svelte";
  import type { GameHeader, Judgment } from "$lib/chess/types";
  import type { Snippet } from "svelte";
  import { judgmentClass, judgmentSign } from "$lib/review";
  import type { NotationStyle } from "$lib/settings.svelte";
  import { openingTitle } from "$lib/chess/opening";
  import OpeningLabel from "$lib/components/games/OpeningLabel.svelte";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    session: GameSession;
    /** Message à la place de la notation (chargement, erreur, aucune partie). */
    message?: string;
    error?: boolean;
    /** Présentation des coups (réglage mémorisé, menu Affichage). */
    notation?: NotationStyle;
    /** Commandes de la fenêtre ajoutées en fin de menu (copier la position…). */
    menuExtra?: MenuItem[];
    /** Jugements de l'analyse (étape 25), par nœud : signe en couleur sur un coup qui n'en a pas. */
    marks?: ReadonlyMap<number, Judgment>;
    /** Sous les coups : bilan de l'analyse. */
    footer?: Snippet;
    /** Une analyse est affichée (menu : « Tout effacer » reste disponible même sans annotation). */
    hasReview?: boolean;
    /** Appelée après chaque suppression du menu ; `all` si tout a été effacé d'un coup. */
    onstripped?: (all: boolean) => void;
  };
  let { session, message = "", error = false, notation = "columns", menuExtra = [], marks, footer, hasReview = false, onstripped }: Props = $props();

  const game = $derived(session.game);
  const nodes = $derived(session.nodes);
  const inline = $derived(notation === "inline");
  const blocks = $derived(nodes.length && !inline ? mainBlocks(nodes) : []);
  const first = $derived(nodes.length ? nodes[0].children[0] : undefined);
  const intro = $derived(nodes.length ? visibleComments(nodes[0].commentsAfter) : []);
  const empty = $derived(nodes.length > 0 && nodes[0].children.length === 0);

  // Coup courant surligné et visible. Le surlignage est déplacé directement dans le
  // DOM : une partie très commentée peut afficher des dizaines de milliers de coups,
  // que l'on ne veut pas tous réévaluer à chaque déplacement.
  let moveList = $state<HTMLElement>();
  $effect(() => {
    const n = session.current;
    void blocks;
    void inline;
    const list = moveList;
    tick().then(() => {
      list?.querySelector(".current")?.classList.remove("current");
      const el = list?.querySelector(`[data-n="${n}"]`);
      el?.classList.add("current");
      el?.scrollIntoView({ block: "nearest" });
    });
  });

  const style = $derived(figurineStyle());
  const label = (n: number) => sanParts(nodes[n].san, style);
  const items = (start: number): LineItem[] => lineItems(nodes, start);

  // --- Menu contextuel ---

  let menu = $state<{ x: number; y: number; entries: ContextEntry[] } | null>(null);

  /** Supprime une sorte d'annotation de toute la partie, puis prévient le parent. */
  function strip(what: "variations" | "comments" | "nags") {
    session.strip(what);
    onstripped?.(false);
  }

  /** Tout effacer : variantes, commentaires et signes, puis l'analyse affichée. */
  function clearAll() {
    session.strip("variations");
    session.strip("comments");
    session.strip("nags");
    onstripped?.(true);
  }

  function entries(): ContextEntry[] {
    const n = session.current;
    const node = nodes[n];
    if (!node) return [];
    const nags = node.nags ?? [];
    const start = session.variationStart(n);
    const has = session.contents();
    const sign = (code: number): PaletteButton => {
      const s = nagSign(code, style);
      return {
        text: s.text,
        title: s.title ?? "",
        cb: s.cb,
        cls: s.kind ? `nag-${s.kind}` : undefined,
        active: nags.includes(code) || (code === 8 && nags.includes(7)),
        run: () => session.toggleNag(n, code),
      };
    };
    const out: ContextEntry[] = [];
    if (n > 0) {
      out.push(
        { palette: MOVE_NAG_CODES.map(sign), label: t("notation.signs.move") },
        { palette: POSITION_NAG_CODES.map(sign), label: t("notation.signs.position") },
        { palette: OTHER_NAG_CODES.map(sign), label: t("notation.signs.other") },
        { label: t("notation.signs.clear"), run: () => session.clearNags(n), disabled: !nags.length },
      );
    }
    out.push(
      ...(n > 0 ? [{ label: t("notation.diagram"), checked: session.hasDiagram(n), run: () => session.toggleDiagram(n) }] : []),
      {
        label: n > 0 ? t("notation.comment.after") : t("notation.comment.before"),
        shortcut: t("notation.shortcut.comment"),
        run: () => editComment(n),
      },
      ...(n > 0
        ? [{ label: t("notation.comment.beforeMove"), shortcut: t("notation.shortcut.commentBefore"), run: () => editCommentBefore(n) }]
        : []),
      "separator",
      { label: t("notation.variation.promote"), run: session.promoteVariation, disabled: start === null },
      { label: t("notation.variation.delete"), run: session.deleteVariation, disabled: start === null },
      { label: t("notation.remaining.delete"), run: session.deleteRemaining, disabled: !node.children.length },
      "separator",
      {
        label: start !== null && session.isFolded(start) ? t("notation.variation.unfold") : t("notation.variation.fold"),
        run: () => start !== null && session.toggleFold(start),
        disabled: start === null,
      },
      { label: t("notation.variation.foldAll"), run: session.foldAll, disabled: !has.variations },
      { label: t("notation.variation.unfoldAll"), run: session.unfoldAll, disabled: session.folded.size === 0 },
      "separator",
      { label: t("notation.variation.start"), run: () => session.go(start), disabled: start === null || start === n },
      {
        label: t("notation.variation.exit"),
        run: () => start !== null && session.go(nodes[start].parent),
        disabled: start === null,
      },
      { label: t("notation.variation.previous"), shortcut: t("notation.shortcut.previousVariation"), run: () => session.sibling(-1) },
      { label: t("notation.variation.next"), shortcut: t("notation.shortcut.nextVariation"), run: () => session.sibling(1) },
      "separator",
      { label: t("notation.strip.variations"), run: () => strip("variations"), disabled: !has.variations },
      { label: t("notation.strip.comments"), run: () => strip("comments"), disabled: !has.comments },
      { label: t("notation.strip.nags"), run: () => strip("nags"), disabled: !has.nags },
      {
        label: t("notation.strip.all"),
        run: clearAll,
        disabled: !has.variations && !has.comments && !has.nags && !hasReview,
      },
    );
    if (menuExtra.length) out.push("separator", ...menuExtra);
    return out;
  }

  /** Clic droit : le coup visé devient le coup affiché, puis le menu s'ouvre. */
  function oncontextmenu(e: MouseEvent) {
    e.preventDefault();
    const target = (e.target as Element).closest<HTMLElement>("[data-n]");
    if (target) session.go(Number(target.dataset.n));
    menu = { x: e.clientX, y: e.clientY, entries: entries() };
  }

  /** Touche Menu ou Maj+F10 : menu ouvert sous le coup affiché. */
  export function openMenu() {
    if (!game || !moveList) return;
    const el = moveList.querySelector<HTMLElement>(`[data-n="${session.current}"]`) ?? moveList;
    const r = el.getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 2, entries: entries() };
  }

  // --- Commentaire ---

  let commentOpen = $state(false);
  let commentNode = $state(0);
  let commentText = $state("");
  let commentField = $state<HTMLTextAreaElement>();
  let commentMode = $state<"after" | "before">("after");

  /** Ctrl+A (ou menu) : commentaire après le coup affiché, ou avant le premier coup. */
  export function editComment(n = session.current) {
    if (!game) return;
    commentNode = n;
    commentMode = "after";
    commentText = session.commentAfter(n).split("[#]").join(" ").replace(/\s+/g, " ").trim();
    commentOpen = true;
    tick().then(() => commentField?.select());
  }

  /** Ctrl+Maj+A (ou menu) : commentaire avant le coup affiché ; sur la position de départ, celui d'introduction. */
  export function editCommentBefore(n = session.current) {
    if (n <= 0) return editComment(0);
    if (!game) return;
    commentNode = n;
    commentMode = "before";
    commentText = session.commentBefore(n);
    commentOpen = true;
    tick().then(() => commentField?.select());
  }

  function saveComment() {
    if (commentMode === "before") session.setCommentBefore(commentNode, commentText);
    else session.setCommentAfter(commentNode, session.hasDiagram(commentNode) ? `${commentText} [#]` : commentText);
    commentOpen = false;
  }

  const commentTitle = $derived(
    commentNode > 0 && nodes[commentNode]
      ? t(commentMode === "before" ? "notation.comment.titleBefore" : "notation.comment.titleAfter", {
          move: `${nodes[commentNode].number}${nodes[commentNode].white ? "." : "..."} ${figurine(nodes[commentNode].san)}`,
        })
      : t("notation.comment.titleStart"),
  );

  const resultText = (r: string) => r.replace("1/2", "½").replace("1/2", "½");

  /** Sous l'ouverture : tournoi (ronde), lieu, date — seulement ce qui est connu. */
  function gameEvent(h: GameHeader) {
    const known = (s: string) => (s && s !== "?" ? s : "");
    // `1982.10.07` → `07.10.1982` ; `1982.??.??` → `1982`.
    const date = h.date
      .split(".")
      .filter((p) => p && !p.includes("?"))
      .reverse()
      .join(".");
    const round = known(h.round);
    const event = known(h.event);
    return [
      { text: event && round ? `${event} (${round})` : event, title: t("notation.event.round") },
      { text: known(h.site), title: t("notation.event.place") },
      { text: date, title: t("notation.event.date") },
    ].filter((f) => f.text);
  }
</script>

<!-- Un coup cliquable : figurines, appréciation en couleur, autres symboles. -->
{#snippet move(n: number, prefix: string, cls: string)}
  {@const nags = splitNags(nodes[n].nags, style)}
  <button class={cls} class:provisional={nodes[n].provisional} data-n={n} onclick={() => session.go(n)}>
    {#if prefix}<span class="mnum tabular">{prefix}</span>{/if}<span class="san"><Signs parts={label(n)} /></span
    >{#if nags.move}<span class="nag nag-{nags.move.kind}">{nags.move.symbol}</span>{:else if marks?.has(n)}{@const j = marks.get(n)!}<span
        class="nag review-mark {judgmentClass[j]}"
        title={t("notation.analysis")}>{judgmentSign[j]}</span
      >{/if}{#each nags.others as o, i (i)}<span
        class="nag-other"
        class:cb={o.cb}
        title={o.title}>{o.text}</span
      >{/each}
  </button>
{/snippet}

<!-- Petit triangle au début d'une variante : la replie (seul son premier coup reste) ou la déplie. -->
{#snippet fold(start: number)}
  {@const folded = session.isFolded(start)}
  <button
    class="fold"
    class:folded
    aria-expanded={!folded}
    title={folded ? t("notation.variation.unfoldTitle") : t("notation.variation.foldTitle")}
    onclick={() => session.toggleFold(start)}
    ><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M3.5 1.5 7 5l-3.5 3.5" /></svg></button
  >
{/snippet}

<!-- Variante repliée : son premier coup, puis « … ». -->
{#snippet foldedLine(start: number, cls: string)}
  {@const n = nodes[start]}
  {@render move(start, n.white ? `${n.number}.` : `${n.number}...`, cls)}<span class="more" title={t("notation.variation.folded")}
    >…</span
  >
{/snippet}

<!-- Une variante en texte continu ; les sous-variantes s'imbriquent entre parenthèses. -->
{#snippet line(start: number)}
  {#each items(start) as it, i (i)}
    {#if it.kind === "move"}
      {@render move(it.node, it.prefix, "vmove")}
    {:else if it.kind === "comment"}
      <span class="comment"><Signs parts={commentParts(it.text, style)} /></span>
    {:else}
      <span class="sub">({@render fold(it.start)}{#if session.isFolded(it.start)}{@render foldedLine(it.start, "vmove")}{:else}{@render
          line(it.start)}{/if})</span
      >
    {/if}
  {/each}
{/snippet}

<!-- Texte continu : profondeur 0 = ligne principale, 1 = variante, 2 et plus = sous-variante. -->
{#snippet inlineLine(start: number, depth: number)}
  {#each lineItems(nodes, start, depth === 0) as it, i (i)}
    {#if it.kind === "move"}
      {@render move(it.node, it.prefix, depth === 0 ? "imove main" : "imove")}
    {:else if it.kind === "comment"}
      <span class="icomment"><Signs parts={commentParts(it.text, style)} /></span>
    {:else}
      <!-- Variante de la ligne principale : à la ligne, en retrait ; plus profond : dans le texte. -->
      <span class="ivar" class:deep={depth >= 1} class:block={depth === 0}
        >({@render fold(it.start)}{#if session.isFolded(it.start)}{@render foldedLine(it.start, "imove")}{:else}{@render
            inlineLine(it.start, depth + 1)}{/if})</span
      >
    {/if}
  {/each}
{/snippet}

<section class="notation" aria-label={t("notation.panel.label")}>
  {#if game}
    {@const h = game.header}
    <!-- Les joueurs sont au-dessus et au-dessous de l'échiquier : ici, l'ouverture,
         puis en petit et en italique le tournoi, le lieu et la date. -->
    {@const e = session.blank ? [] : gameEvent(h)}
    {#if !session.blank && (h.eco || h.opening || e.length)}
      <header class="players">
        {#if h.eco || h.opening}
          <p class="line eco" title={openingTitle(h) || t("notation.opening.fallback")}><OpeningLabel {h} /></p>
        {/if}
        {#if e.length}
          <p class="line event">{#each e as f, i (i)}<span title={f.title}>{f.text}</span>{/each}</p>
        {/if}
      </header>
    {/if}
    {#if session.edited}
      <p class="edited" role="status">{t("notation.edited")}</p>
    {/if}

    <div class="moves" bind:this={moveList} role="region" aria-label={t("notation.moves.label")} {oncontextmenu}>
      {#each intro as c, i (i)}
        <p class="intro comment"><Signs parts={commentParts(c, style)} /></p>
      {/each}
      {#if inline && first !== undefined}
        <p class="inline">{@render inlineLine(first, 0)}</p>
      {/if}
      {#each blocks as b, i (i)}
        {#if b.kind === "row"}
          <div class="row">
            <span class="num tabular">{b.number}.</span>
            {#each [b.white, b.black] as n, side (side)}
              {#if n === null}
                <span class="move empty">{side === 0 ? "…" : ""}</span>
              {:else}
                {@render move(n, "", "move")}
              {/if}
            {/each}
          </div>
        {:else}
          <div class="break">
            {#each b.comments as c, j (j)}
              <p class="comment"><Signs parts={commentParts(c, style)} /></p>
            {/each}
            {#each b.variations as v (v)}
              <p class="variation">
                {@render fold(v)}{#if session.isFolded(v)}{@render foldedLine(v, "vmove")}{:else}{@render line(v)}{/if}
              </p>
            {/each}
          </div>
        {/if}
      {/each}
      {#if h.result && h.result !== "*"}
        <p class="result tabular">{resultText(h.result)}</p>
      {/if}
      {#if empty}
        <p class="muted placeholder-text">{t("notation.empty")}</p>
      {/if}
    </div>
  {/if}

  {#if game && footer}{@render footer()}{/if}

  {#if message}
    <p class="message" class:error class:overlay={!!game} role={error ? "alert" : "status"}>{message}</p>
  {/if}
</section>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} entries={menu.entries} label={t("notation.menu.label")} onclose={() => (menu = null)} />
{/if}

<Dialog title={commentTitle} bind:open={commentOpen} width="30rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <textarea
    class="comment-field"
    rows="5"
    bind:this={commentField}
    bind:value={commentText}
    aria-label={t("notation.comment.field")}
    onkeydown={(e) => {
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        saveComment();
      }
    }}
  ></textarea>
  <p class="hint">{t("notation.comment.hint")}</p>
  {#snippet actions()}
    <Button variant="primary" onclick={saveComment}>{t("common.ok")}</Button>
  {/snippet}
</Dialog>

<style>
  .notation {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    background: var(--bg-surface);
  }

  /* En-tête centré : l'ouverture et son code ECO, puis tournoi, lieu et date. */
  .players {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
    text-align: center;
  }
  .line {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .result {
    margin-left: var(--space-4);
    font-weight: var(--weight-bold);
  }
  .event {
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-style: italic;
  }
  .event span + span {
    margin-left: var(--space-3);
  }
  .eco {
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
  }
  .edited {
    flex: none;
    padding: var(--space-1) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--accent-subtle);
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }
  /* Coups ajoutés à la main : italique et bleu. Deux classes pour l'emporter sur
     `.imove` (notation en ligne), qui remet la police à zéro avec `font: inherit`. */
  .provisional,
  .imove.provisional {
    font-style: italic;
    color: var(--accent) !important;
  }

  .moves {
    flex: 1;
    min-height: 0;
    padding: var(--space-1) 0;
    overflow-y: auto;
    font-size: var(--text-md);
  }
  .row {
    content-visibility: auto;
    contain-intrinsic-size: auto 24px;
    display: grid;
    grid-template-columns: 3rem minmax(0, 9rem) minmax(0, 9rem);
    align-items: center;
  }
  .num {
    padding-right: var(--space-2);
    text-align: right;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .move,
  .vmove {
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    cursor: pointer;
    font-family: var(--font-sans), "Segoe UI Symbol";
    white-space: nowrap;
  }
  /* Ligne principale : en gras et un peu plus grande, comme dans la notation en ligne. */
  .move {
    height: 24px;
    padding: 0 var(--space-2);
    text-align: left;
    font-size: 1.1em;
    font-weight: var(--weight-bold);
  }
  .move:hover,
  .vmove:hover {
    background: var(--bg-hover);
  }
  /* Seul le fond change : une graisse différente élargirait le texte et forcerait
     la remise en page de toute la notation. */
  .move:global(.current),
  .vmove:global(.current) {
    background: var(--bg-selected);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .move.empty {
    display: flex;
    align-items: center;
    color: var(--text-muted);
    cursor: default;
  }

  /* Coupure de la grille : commentaires et variantes en pleine largeur. */
  .break {
    content-visibility: auto;
    contain-intrinsic-size: auto 120px;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-1-5) var(--space-3) var(--space-1-5) var(--space-3);
    border-left: 2px solid var(--border);
    margin: var(--space-1) 0 var(--space-1) var(--space-4);
    font-size: var(--text-sm);
    line-height: 1.6;
  }
  .variation {
    color: var(--text-primary);
  }
  .vmove {
    padding: 0 var(--space-0-5);
    color: inherit;
    font-size: inherit;
    font-weight: var(--weight-medium);
    line-height: inherit;
  }
  .variation .comment {
    color: var(--text-secondary);
  }
  .mnum {
    margin-right: var(--space-0-5);
    color: var(--text-muted);
  }
  .sub {
    color: var(--text-muted);
  }
  .comment {
    color: var(--text-primary);
    margin: 0 var(--space-0-5);
  }
  p.comment {
    margin: 0;
  }
  .intro {
    padding: var(--space-2) var(--space-3);
    font-size: var(--text-sm);
    line-height: 1.6;
  }

  /* --- Notation en ligne --- */
  .inline {
    padding: var(--space-2) var(--space-3);
    line-height: 1.8;
    overflow-wrap: anywhere;
  }
  .imove {
    padding: 0 2px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-weight: var(--weight-regular);
    white-space: nowrap;
    cursor: pointer;
  }
  /* Coups de la ligne principale un peu plus grands : repérables d'un coup d'œil. */
  .imove.main {
    font-size: 1.1em;
    font-weight: var(--weight-bold);
  }
  .imove:hover {
    background: var(--bg-hover);
  }
  .imove:global(.current) {
    background: var(--bg-selected);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .ivar.deep {
    font-style: italic;
  }
  /* Variante de la ligne principale : son propre paragraphe, en léger retrait. */
  .ivar.block {
    display: block;
    margin: var(--space-0-5) 0 var(--space-0-5) var(--space-5);
    line-height: 1.65;
  }
  .icomment {
    margin: 0 var(--space-0-5);
    color: var(--comment);
  }

  /* Repli des variantes : petit triangle, pointé vers le bas quand la variante est dépliée. */
  .fold {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
    margin: 0 2px 0 0;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 3px;
    background: var(--bg-surface);
    color: var(--text-muted);
    vertical-align: -2px;
    cursor: pointer;
    font-style: normal;
  }
  .fold:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .fold svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    transform: rotate(90deg);
    transition: transform 0.1s;
  }
  .fold.folded svg {
    transform: none;
  }
  .fold.folded {
    border-color: var(--accent);
    color: var(--accent);
  }
  .more {
    margin-left: 1px;
    color: var(--text-muted);
  }
  .comment-field {
    width: 100%;
    padding: var(--space-1-5) var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
    resize: vertical;
  }
  .hint {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }

  .nag {
    margin-left: 1px;
    font-weight: var(--weight-bold);
  }
  .nag-good { color: var(--nag-good); }
  .nag-mistake { color: var(--nag-mistake); }
  .nag-brilliant { color: var(--nag-brilliant); }
  .nag-blunder { color: var(--nag-blunder); }
  .nag-interesting { color: var(--nag-interesting); }
  .nag-dubious { color: var(--nag-dubious); }
  /* Signe venu de l'analyse, pas encore dans la partie : un peu plus discret. */
  .review-mark {
    opacity: 0.85;
  }
  .nag-other {
    margin-left: 3px;
    color: var(--text-secondary);
    font-family: "Segoe UI Symbol", var(--font-sans);
  }
  /* Signe dessiné par la police FigurineCB (son caractère n'a pas le même sens ailleurs). */
  .nag-other.cb {
    font-family: "FigurineCB AriesSP", "Segoe UI Symbol", var(--font-sans);
  }
  .result {
    padding: var(--space-2) var(--space-3);
    text-align: center;
    font-weight: var(--weight-semibold);
  }
  .placeholder-text {
    padding: var(--space-3);
  }

  .message {
    padding: var(--space-6) var(--space-4);
    text-align: center;
    color: var(--text-muted);
  }
  .message.overlay {
    position: absolute;
    inset: auto var(--space-2) var(--space-2);
    padding: var(--space-1-5) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
  }
  .message.error {
    color: var(--danger);
  }
</style>
