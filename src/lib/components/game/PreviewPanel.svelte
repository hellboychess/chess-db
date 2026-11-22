<script lang="ts">
  // Aperçu de la partie sélectionnée dans la liste : petit échiquier qui parcourt
  // la ligne principale (sans variantes), à la molette ou avec les petits boutons.
  // Le clavier reste à la liste ; Entrée y ouvre la partie dans sa fenêtre.
  import Board from "$lib/components/board/Board.svelte";
  import { figurineStyle, settings } from "$lib/settings.svelte";
  import { figurine, moveParts, sanParts, splitNags } from "$lib/chess/notation";
  import Signs from "./Signs.svelte";
  import { STARTING_FEN } from "$lib/chess/board";
  import { lineFrom } from "$lib/chess/tree";
  import type { Game } from "$lib/chess/types";
  import { openingTitle } from "$lib/chess/opening";
  import OpeningLabel from "$lib/components/games/OpeningLabel.svelte";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    game: Game | null;
    /** Message à la place de la partie (chargement, erreur, liste vide). */
    message?: string;
    onopen?: () => void;
    /** Position affichée et coups qui y mènent (recherche de position), null sans partie. */
    position?: { fen: string; label: string } | null;
  };
  let { game, message = "", onopen, position = $bindable(null) }: Props = $props();

  /** Nœuds de la ligne principale, position de départ comprise. */
  const line = $derived(game ? [0, ...lineFrom(game.nodes, 0).filter((n) => n !== 0)] : [0]);
  let ply = $state(0);
  $effect.pre(() => {
    void game;
    ply = 0;
  });
  const node = $derived(game?.nodes[line[ply]] ?? null);
  const go = (p: number) => (ply = Math.max(0, Math.min(line.length - 1, p)));

  let wrap: HTMLDivElement;
  let acc = 0;
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return;
      e.preventDefault();
      const delta = e.deltaMode === 0 ? e.deltaY : e.deltaY * 50;
      acc = Math.abs(delta) >= 50 ? delta : acc + delta;
      if (Math.abs(acc) >= 50) {
        go(ply + (acc > 0 ? 1 : -1));
        acc = 0;
      }
    };
    wrap.addEventListener("wheel", onWheel, { passive: false });
    return () => wrap.removeEventListener("wheel", onWheel);
  });

  // Position affichée, pour la recherche de position : « 1.e4 c5 2.Cf3 ».
  $effect(() => {
    if (!game || !node) {
      position = null;
      return;
    }
    const moves = line.slice(1, ply + 1).map((n, i) => {
      const m = game.nodes[n];
      const san = figurine(m.san);
      return m.white ? `${m.number}.${san}` : i === 0 ? `${m.number}…${san}` : san;
    });
    position = { fen: node.fen, label: moves.length ? moves.join(" ") : t("lists.preview.startPosition") };
  });

  const label = $derived(
    !node || ply === 0 ? t("lists.preview.start") : `${node.number}${node.white ? "." : "…"} ${figurine(node.san)}`,
  );
  const labelParts = $derived(
    !node || ply === 0 ? [{ text: t("lists.preview.start") }] : moveParts(node.number, node.white, node.san, figurineStyle()),
  );
  // Coups de la ligne principale sous l'échiquier : le coup affiché reste visible.
  const style = $derived(figurineStyle());
  let movesEl = $state<HTMLElement>();
  $effect(() => {
    void ply;
    void game;
    movesEl?.querySelector(".current")?.scrollIntoView({ block: "nearest" });
  });

  const known = (s: string) => (s && s !== "?" ? s : "");
  const elo = (n: number) => (n > 0 ? ` ${n}` : "");
  const result = (r: string) => (r === "*" ? "" : r.replace("1/2-1/2", "½-½"));
</script>

<section class="preview" aria-label={t("lists.preview.label")}>
  <div class="board" bind:this={wrap}>
    <Board
      fen={node?.fen ?? STARTING_FEN}
      lastMove={!node || ply === 0 ? null : node.uci}
      pieceSet={settings.pieceSet}
      coordinates={settings.coordinates}
      animate={settings.pieceDuration > 0}
      drawable={false}
      label={t("lists.preview.board", { label })}
    />
  </div>

  <div class="nav" role="toolbar" aria-label={t("lists.preview.toolbar")}>
    <button onclick={() => go(0)} disabled={ply === 0} aria-label={t("lists.preview.first")} title={t("lists.preview.first")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
    </button>
    <button onclick={() => go(ply - 1)} disabled={ply === 0} aria-label={t("lists.preview.previous")} title={t("lists.preview.previous.title")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
    </button>
    <span class="ply tabular" aria-live="polite"><Signs parts={labelParts} /></span>
    <button onclick={() => go(ply + 1)} disabled={ply >= line.length - 1} aria-label={t("lists.preview.next")} title={t("lists.preview.next.title")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
    </button>
    <button onclick={() => go(line.length - 1)} disabled={ply >= line.length - 1} aria-label={t("lists.preview.last")} title={t("lists.preview.last")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
    </button>
  </div>

  {#if message}
    <p class="message muted">{message}</p>
  {:else if game}
    {@const h = game.header}
    <dl class="header">
      <dt><span class="swatch white" aria-hidden="true"></span><span class="visually-hidden">{t("common.white")}</span></dt>
      <dd>{known(h.white) || t("lists.preview.unknown")}<span class="muted tabular">{elo(h.whiteElo)}</span></dd>
      <dt><span class="swatch black" aria-hidden="true"></span><span class="visually-hidden">{t("common.black")}</span></dt>
      <dd>{known(h.black) || t("lists.preview.unknown")}<span class="muted tabular">{elo(h.blackElo)}</span></dd>
    </dl>
    <p class="event muted">
      {[result(h.result), known(h.event), known(h.date.replace(/\.\?\?/g, ""))].filter(Boolean).join(" · ")}
    </p>
    {#if h.eco || h.opening}
      <p class="event muted" title={openingTitle(h)}><OpeningLabel {h} /></p>
    {/if}
    {#if line.length > 1}
      <div class="moves" bind:this={movesEl} role="group" aria-label={t("lists.preview.moves")}>
        {#each line as n, i (n)}
          {#if i > 0}
            {@const m = game.nodes[n]}
            {@const nag = splitNags(m.nags).move}
            <button class="pm" class:current={i === ply} aria-current={i === ply ? "step" : undefined} onclick={() => go(i)}
              >{#if m.white || i === 1}<span class="num tabular">{m.number}{m.white ? "." : "…"}</span>{/if}<Signs
                parts={sanParts(m.san, style)}
              />{#if nag}<span class="nag nag-{nag.kind}">{nag.symbol}</span>{/if}</button
            >
          {/if}
        {/each}
      </div>
    {/if}
    <button class="open" onclick={onopen}>{t("lists.preview.open")} <kbd>{t("lists.preview.enter")}</kbd></button>
  {/if}
</section>

<style>
  .preview {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    height: 100%;
    padding: var(--space-3);
    overflow-y: auto;
    background: var(--bg-surface);
  }
  .board {
    flex: none;
  }
  .nav {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-0-5);
  }
  .nav button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 22px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .nav button:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .nav button:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .nav svg {
    width: 12px;
    height: 12px;
    fill: currentColor;
  }
  .nav svg path {
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .ply {
    min-width: 6.5rem;
    text-align: center;
    color: var(--text-secondary);
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-size: var(--text-sm);
  }
  .header {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-0-5) var(--space-2);
    margin: var(--space-1) 0 0;
    font-weight: var(--weight-semibold);
  }
  .header dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .header dd .muted {
    font-weight: var(--weight-regular);
  }
  .swatch {
    display: block;
    width: 9px;
    height: 9px;
    border: 1px solid var(--stat-border);
    border-radius: var(--radius-full);
  }
  .swatch.white {
    background: var(--stat-white);
  }
  .swatch.black {
    background: var(--stat-black);
  }
  .event {
    font-size: var(--text-xs);
  }
  .moves {
    flex: 1 1 0;
    min-height: 4.5rem;
    overflow-y: auto;
    padding: var(--space-1) 0;
    border-top: 1px solid var(--border-subtle);
    border-bottom: 1px solid var(--border-subtle);
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-size: var(--text-sm);
    line-height: 1.7;
  }
  .pm {
    padding: 0 2px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    white-space: nowrap;
    cursor: pointer;
  }
  .pm:hover {
    background: var(--bg-hover);
  }
  .pm.current {
    background: var(--bg-selected);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .num {
    margin-right: 2px;
    color: var(--text-muted);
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
  .open {
    flex: none;
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--control-h-sm);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .open:hover {
    border-color: var(--border-strong);
  }
  .message {
    padding: var(--space-2) 0;
    font-size: var(--text-sm);
    text-align: center;
  }
</style>
