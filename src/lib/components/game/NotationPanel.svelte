<script lang="ts">
  // Panneau Notation : joueurs en tête, puis les coups de la partie avec variantes,
  // commentaires et appréciations (NAG). Un clic sur un coup l'affiche.
  // Deux présentations : « en colonnes » (feuille de partie, variantes et
  // commentaires en encart) ou « en ligne » (texte continu : ligne principale en
  // gras, variantes entre parenthèses en maigre, sous-variantes en italique,
  // commentaires en couleur).
  import { tick } from "svelte";
  import { commentParts, sanParts, splitNags } from "$lib/chess/notation";
  import { figurineStyle } from "$lib/settings.svelte";
  import Signs from "./Signs.svelte";
  import { lineItems, mainBlocks, visibleComments, type LineItem } from "$lib/chess/tree";
  import type { GameSession } from "$lib/game/session.svelte";
  import type { NotationStyle } from "$lib/settings.svelte";

  type Props = {
    session: GameSession;
    /** Message à la place de la notation (chargement, erreur, aucune partie). */
    message?: string;
    error?: boolean;
    /** Présentation des coups (réglage mémorisé, menu Affichage). */
    notation?: NotationStyle;
  };
  let { session, message = "", error = false, notation = "columns" }: Props = $props();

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

  const elo = (n: number) => (n > 0 ? String(n) : "");
  const name = (s: string) => (s && s !== "?" ? s : "Inconnu");
  const resultText = (r: string) => r.replace("1/2", "½").replace("1/2", "½");
</script>

<!-- Un coup cliquable : figurines, appréciation en couleur, autres symboles. -->
{#snippet move(n: number, prefix: string, cls: string)}
  {@const nags = splitNags(nodes[n].nags, style)}
  <button class={cls} class:provisional={nodes[n].provisional} data-n={n} onclick={() => session.go(n)}>
    {#if prefix}<span class="mnum tabular">{prefix}</span>{/if}<span class="san"><Signs parts={label(n)} /></span
    >{#if nags.move}<span class="nag nag-{nags.move.kind}">{nags.move.symbol}</span>{/if}{#each nags.others as o, i (i)}<span
        class="nag-other"
        class:cb={o.cb}
        title={o.title}>{o.text}</span
      >{/each}
  </button>
{/snippet}

<!-- Une variante en texte continu ; les sous-variantes s'imbriquent entre parenthèses. -->
{#snippet line(start: number)}
  {#each items(start) as it, i (i)}
    {#if it.kind === "move"}
      {@render move(it.node, it.prefix, "vmove")}
    {:else if it.kind === "comment"}
      <span class="comment"><Signs parts={commentParts(it.text, style)} /></span>
    {:else}
      <span class="sub">({@render line(it.start)})</span>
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
      <span class="ivar" class:deep={depth >= 1}>({@render inlineLine(it.start, depth + 1)})</span>
    {/if}
  {/each}
{/snippet}

<section class="notation" aria-label="Notation">
  {#if game}
    {@const h = game.header}
    <header class="players" class:blank={session.blank}>
      {#if session.blank}
        <p class="player"><span class="name">{h.white}</span></p>
      {:else}
      <p class="player">
        <span class="swatch white" aria-hidden="true"></span>
        <span class="name">{name(h.white)}</span>
        <span class="elo tabular">{elo(h.whiteElo)}</span>
      </p>
      <p class="player">
        <span class="swatch black" aria-hidden="true"></span>
        <span class="name">{name(h.black)}</span>
        <span class="elo tabular">{elo(h.blackElo)}</span>
      </p>
      {/if}
    </header>
    {#if session.edited}
      <p class="edited" role="status">Coups ajoutés en italique : non enregistrés, perdus en changeant de partie.</p>
    {/if}

    <div class="moves" bind:this={moveList} role="region" aria-label="Coups de la partie">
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
              <p class="variation">{@render line(v)}</p>
            {/each}
          </div>
        {/if}
      {/each}
      {#if h.result && h.result !== "*"}
        <p class="result tabular">{resultText(h.result)}</p>
      {/if}
      {#if empty}
        <p class="muted placeholder-text">Aucun coup enregistré pour cette partie.</p>
      {/if}
    </div>
  {/if}

  {#if message}
    <p class="message" class:error class:overlay={!!game} role={error ? "alert" : "status"}>{message}</p>
  {/if}
</section>

<style>
  .notation {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    background: var(--bg-surface);
  }

  .players {
    flex: none;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
  }
  .player {
    display: flex;
    align-items: center;
    gap: var(--space-1-5);
    min-width: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .elo {
    color: var(--text-muted);
    font-size: var(--text-sm);
    font-weight: var(--weight-regular);
  }
  .players.blank {
    grid-template-columns: 1fr;
  }
  .edited {
    flex: none;
    padding: var(--space-1) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--accent-subtle);
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }
  .provisional {
    font-style: italic;
    color: var(--accent) !important;
  }
  .swatch {
    width: 9px;
    height: 9px;
    flex: none;
    border-radius: var(--radius-full);
    border: 1px solid var(--stat-border);
  }
  .swatch.white {
    background: var(--stat-white);
  }
  .swatch.black {
    background: var(--stat-black);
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
  .icomment {
    margin: 0 var(--space-0-5);
    color: var(--comment);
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
  .nag-other {
    margin-left: 3px;
    color: var(--text-secondary);
    font-family: "Segoe UI Symbol", var(--font-sans);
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
